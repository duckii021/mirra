"""Fog Mirror worker: live protocol, GPU frames, two-hand tracking and virtual output."""
import argparse
import json
import math
import os
from pathlib import Path
import queue
import sys
import time
import uuid

import cv2
import numpy as np

from mirra.core.camera import open_camera, window_closed
from mirra.core.ipc import configure_stdio_utf8, emit, start_stdin_listener
from mirra.core.models import ensure_models
from mirra.core.paths import get_app_dir
from .config import ConfigStore, FogConfig, validate_patch
from .preview import Preview
from .protocol import decode_command
from .settings import MODEL_URLS, WINDOW_TITLE


def parse_size(value: str) -> tuple[int, int]:
    try:
        parts = value.lower().split('x')
        if len(parts) != 2: raise ValueError()
        width, height = map(int, parts)
        if min(width, height) < 16 or max(width, height) > 8192 or width * height > 33_177_600:
            raise ValueError()
        return width, height
    except (ValueError, TypeError):
        raise argparse.ArgumentTypeError('Use WIDTHxHEIGHT within 16..8192px and 33 MP.') from None


class StopRequested(Exception):
    pass


class Worker:
    def __init__(self, args):
        self.args = args
        self.session = uuid.uuid4().hex
        self.commands = queue.Queue()
        self.config = FogConfig()
        self.revision = -1
        self.configured = False
        self.renderer = self.audio = self.capture = self.inference = self.writer = self.vcam = None
        self.last_frame = None
        self.manual_until = 0.
        self.format_choice = None
        self.pending_format = None
        self.debug = False
        self._resources = []

    def event(self, kind, **payload):
        emit(self.args.worker, kind, session=self.session, **payload)

    def own(self, resource):
        self._resources.append(resource)
        return resource

    def drain(self):
        for _ in range(128):
            try: raw = self.commands.get_nowait()
            except queue.Empty: break
            if raw == 'stop': raise StopRequested()
            if raw == 'hud': self.debug = not self.debug; continue
            command = None
            try:
                command = decode_command(raw)
                if command.get('session') != self.session: continue
                if command['type'] == 'configure':
                    revision = command['revision']
                    if revision < self.revision: continue
                    updated = validate_patch(self.config, command['patch'])
                    previous = self.config
                    self.config = updated
                    if self.renderer: self.renderer.configure(updated)
                    if self.audio and updated.mic_device != previous.mic_device:
                        self.audio.set_device(updated.mic_device)
                    self.revision = revision
                    self.configured = True
                    self.event('config_applied', revision=revision, config=updated.to_dict())
                else:
                    self.action(command)
            except (ValueError, TypeError, KeyError, OSError) as error:
                self.event('command_error', request_id=command.get('request_id', '') if command else '',
                           revision=command.get('revision', -1) if command else -1, message=str(error))
        if self.writer:
            for result in self.writer.results():
                kind = result.pop('type')
                self.event(kind, **result)

    def action(self, command):
        name, payload = command['name'], command['payload']
        identifier = command['request_id']
        if name == 'confirm_format':
            if (type(payload.get('accepted')) is not bool or payload.get('size') != self.pending_format):
                raise ValueError('Xác nhận kích thước camera không còn hợp lệ.')
            self.format_choice = payload['accepted']
        elif name == 'fog_hold':
            if type(payload.get('active')) is not bool: raise ValueError('Invalid hold state')
            self.manual_until = time.monotonic() + .5 if payload['active'] else 0.
        elif name == 'remeasure_noise':
            if self.audio: self.audio.remeasure()
        elif name == 'clear':
            if self.renderer: self.renderer.clear()
        elif name == 'undo':
            if self.renderer: self.renderer.undo()
        elif name == 'refill':
            if self.renderer: self.renderer.refill()
        elif name == 'save_png':
            if self.last_frame is None or self.writer is None: raise ValueError('Chưa có khung hình để lưu.')
            path = Path(payload.get('path', ''))
            if not path.is_absolute() or path.suffix.lower() != '.png': raise ValueError('Chọn đường dẫn PNG đầy đủ.')
            if not self.writer.submit(identifier, self.last_frame, path): raise ValueError('Đang lưu ảnh trước; thử lại sau.')
            return
        self.event('command_done', request_id=identifier, name=name)

    def wait(self, predicate, timeout, message):
        end = time.monotonic() + timeout
        while not predicate():
            self.drain()
            if time.monotonic() >= end: raise RuntimeError(message)
            time.sleep(.01)
        self.drain()

    def initialize(self):
        if self.args.worker:
            start_stdin_listener(self.commands)
            self.event('worker_ready', microphones=[], pid=os.getpid())
            self.wait(lambda: self.configured, self.args.config_timeout, 'Không nhận được cấu hình từ app trong thời gian chờ.')
        else:
            store = ConfigStore(Path(get_app_dir()) / 'fog_mirror_config.json')
            self.config = store.load()
            if store.error: print('Configuration: ' + store.error, flush=True)
            self.configured = True
        self.event('loading_models')
        paths = ensure_models(MODEL_URLS)
        self.drain()
        self.event('opening_camera', camera=self.args.camera)
        requested = parse_size(self.args.size)
        cap, first = open_camera(self.args.camera, self.args.size)
        if cap is None or first is None:
            raise RuntimeError(f'Không mở được camera {self.args.camera}; kiểm tra quyền webcam hoặc ứng dụng đang sử dụng.')
        try:
            height, width = first.shape[:2]
            actual = (width, height)
            parse_size(f'{width}x{height}')
            fps = cap.get(cv2.CAP_PROP_FPS)
            self.fps = min(30., fps) if math.isfinite(fps) and fps >= 1 else 30.
            if requested != actual:
                if not self.args.worker:
                    raise RuntimeError(f'Camera trả {width}x{height}; chạy lại với --size {width}x{height}.')
                self.pending_format = list(actual)
                self.event('format_confirmation', width=width, height=height)
                self.wait(lambda: self.format_choice is not None, 60, 'Hết thời gian xác nhận độ phân giải.')
                if not self.format_choice: raise StopRequested()
            from .runtime import LatestCapture
            self.capture = self.own(LatestCapture(cap, first))
        except Exception:
            if self.capture is None: cap.release()
            raise
        from .renderer import FogRenderer
        from .runtime import Inference
        from .capture import PngWriter
        self.event('loading_detectors')
        self.inference = self.own(Inference(paths))
        self.renderer = self.own(FogRenderer(actual, self.config))
        self.wait(self.inference.ready.is_set, 30, 'Nhận diện khởi tạo quá lâu.')
        if self.inference.error: raise RuntimeError(self.inference.error)
        self.writer = self.own(PngWriter())
        self.width, self.height = width, height
        self.event('renderer_ready', backend=self.renderer.gpu.rhi.backendName(), width=width, height=height)
        if not self.args.no_vcam:
            try:
                import pyvirtualcam
                self.vcam = self.own(pyvirtualcam.Camera(width=width, height=height, fps=self.fps,
                                                       fmt=pyvirtualcam.PixelFormat.BGR))
            except Exception as error:
                print('Virtual camera unavailable; Preview only: ' + str(error), flush=True)
        self.event('running_vcam' if self.vcam else 'running_preview', width=width, height=height,
                   device=self.vcam.device if self.vcam else None)
        cv2.namedWindow(WINDOW_TITLE, cv2.WINDOW_NORMAL | cv2.WINDOW_FREERATIO)
        scale = min(1., 960 / width, 600 / height)
        cv2.resizeWindow(WINDOW_TITLE, round(width * scale), round(height * scale))

    def run(self):
        from .gestures import GestureEngine
        self.initialize()
        gestures = GestureEngine()
        display = Preview()
        prior_capture = prior_inference = -1
        samples = []
        start = last_inference = last_telemetry = time.monotonic()
        frames = 0
        next_frame = start
        last_fog = start
        while True:
            self.renderer.gpu.app.processEvents()
            self.drain()
            if self.inference.error: raise RuntimeError(self.inference.error)
            now = time.monotonic()
            frame, capture_time, sequence, error = self.capture.latest()
            if error: raise RuntimeError(error)
            if frame.shape[:2] != (self.height, self.width):
                raise RuntimeError('Camera thay đổi kích thước trong khi chạy; dừng và chọn lại độ phân giải.')
            if not self.args.no_flip:
                frame = cv2.flip(frame, 1)
            if sequence != prior_capture:
                self.inference.submit(frame, capture_time, sequence)
                prior_capture = sequence
            hands, _, inference_sequence = self.inference.latest()
            stale = hands and now - max(hand.timestamp_s for hand in hands) > .25
            if inference_sequence != prior_inference or (stale and samples):
                samples = gestures.update([] if stale else hands, now, self.config)
                self.renderer.apply_gestures(samples, now - last_inference)
                last_inference = now
                prior_inference = inference_sequence
            if now < self.manual_until and now - last_fog >= 1 / 30:
                self.renderer.add_fog(1., (.5, .45))
                last_fog = now
            composed = self.renderer.render(frame, capture_time).image_bgr
            self.last_frame = composed
            if self.vcam: self.vcam.send(composed)
            preview = composed.copy()
            self._overlay(preview, samples, now)
            if self.debug:
                if not stale:
                    self._skeleton(preview, hands)
                cv2.putText(preview, f'Fog | hands {len(hands)} | GPU {self.renderer.gpu.readback_ms:.1f}ms',
                            (16, 30), cv2.FONT_HERSHEY_SIMPLEX, .6, (240, 240, 240), 1, cv2.LINE_AA)
            display.show(WINDOW_TITLE, preview)
            key = cv2.pollKey() & 0xff
            if key in (ord('q'), 27) or window_closed(WINDOW_TITLE): break
            if key == 32: self.manual_until = now + .5
            elif key in (ord('z'), ord('Z')): self.renderer.undo()
            elif key == ord('c'): self.renderer.clear()
            elif key == ord('f'): self.renderer.refill()
            elif key == ord('d'): self.debug = not self.debug
            elif key == ord('s'):
                if self.args.worker: self.event('save_requested')
                else: print('Use the app Luu PNG button to select a save location.', flush=True)
            frames += 1
            if now - last_telemetry >= .2:
                self.event('telemetry', fps=frames / max(.001, now - start), width=self.width, height=self.height,
                    audioLevel=0, audioFloor=0, micReady=False, micError='', mouthOpen=0, mouthPucker=0,
                    fogHands=sum(s.state == 'fog' for s in samples),
                    canUndo=self.renderer.mask.can_undo,
                    hands=sum(s.state not in ('lost', 'gap') for s in samples), readbackMs=self.renderer.gpu.readback_ms,
                    frameAgeMs=max(0., (time.monotonic() - capture_time) * 1000))
                last_telemetry = now
            next_frame += 1 / self.fps
            if next_frame < time.monotonic(): next_frame = time.monotonic()
            remaining = next_frame - time.monotonic()
            if remaining > 0: time.sleep(min(remaining, 1 / self.fps))

    def _skeleton(self, image, hands):
        for hand in hands:
            points = np.rint(hand.landmarks[:, :2] * (self.width, self.height)).astype(np.int32)
            cv2.polylines(image, [points[[0, 5, 9, 13, 17]]], True, (150, 190, 160), 1, cv2.LINE_AA)
            for base in (1, 5, 9, 13, 17):
                color = (255, 160, 40) if base == 5 else (150, 230, 170)
                chain = points[:5] if base == 1 else points[base:base + 4]
                cv2.polylines(image, [chain], False, color, 2, cv2.LINE_AA)
                for joint in chain:
                    cv2.circle(image, tuple(joint), 3, color, -1, cv2.LINE_AA)

    def _overlay(self, image, samples, now):
        if not self.config.show_cursor:
            return
        scale = self.height / 720
        for sample in samples:
            center = round(sample.position[0] * self.width), round(sample.position[1] * self.height)
            if sample.progress:
                radius = max(6, round(16 * scale))
                cv2.ellipse(image, center, (radius, radius), -90, 0, 360 * sample.progress,
                            (225, 225, 225), 2, cv2.LINE_AA)
            elif sample.state == 'draw':
                cv2.circle(image, center, max(3, round(5 * scale)), (255, 148, 40), -1, cv2.LINE_AA)
            elif sample.state == 'wipe':
                radius = max(2, round(sample.span * self.height * self.config.wipe_size))
                cv2.circle(image, center, radius, (45, 210, 255), 2, cv2.LINE_AA)
            elif sample.state == 'fog':
                radius = max(6, round((15 + 15 * (now % 1)) * scale))
                cv2.circle(image, center, radius, (255, 255, 255), 2, cv2.LINE_AA)

    def close(self):
        self.manual_until = 0
        for resource in reversed(self._resources):
            try: resource.close()
            except Exception as error: print('Cleanup: ' + str(error), flush=True)
        self._resources.clear()
        cv2.destroyAllWindows()


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(description='Fog Mirror: GPU fog, hand drawing and virtual camera')
    parser.add_argument('--worker', action='store_true')
    parser.add_argument('--camera', type=int, default=0)
    parser.add_argument('--size', default='1280x720', type=lambda value: f'{parse_size(value)[0]}x{parse_size(value)[1]}')
    parser.add_argument('--no-flip', action='store_true')
    parser.add_argument('--no-vcam', action='store_true')
    parser.add_argument('--skip-check', action='store_true')
    parser.add_argument('--config-timeout', type=float, default=8., help=argparse.SUPPRESS)
    args = parser.parse_args(argv)
    configure_stdio_utf8()
    worker = Worker(args)
    code = 0
    try:
        worker.run()
    except (StopRequested, KeyboardInterrupt):
        pass
    except Exception as error:
        worker.event('error', message=str(error))
        print(str(error), file=sys.stderr, flush=True)
        code = 1
    finally:
        worker.close()
        worker.event('stopped', reason='exited')
    if code: raise SystemExit(code)
