"""Run the locally bundled mode canvas in an isolated Qt worker."""
import argparse
import base64
import secrets
from pathlib import Path
from queue import Queue
from threading import Condition, Thread
from time import monotonic

import cv2
import numpy as np
from PySide6.QtCore import QTimer, QUrl
from PySide6.QtGui import QShortcut
from PySide6.QtWidgets import QApplication
from PySide6.QtWebEngineCore import QWebEnginePage, QWebEngineUrlRequestInterceptor
from PySide6.QtWebEngineWidgets import QWebEngineView

from .server import serve_assets
from mirra.core.camera import open_camera
from mirra.core.ipc import configure_stdio_utf8, emit, start_stdin_listener
from mirra.core.paths import resolve_mode_assets_dir


FRAME_RATE = 30


class LatestCamera:
    """Drain webcam buffers independently of rendering. Never queue stale images."""

    def __init__(self, capture, tracker=None):
        self.tracker = tracker
        self.capture = capture
        self.condition = Condition()
        self.stopped = False
        self.latest = None
        self.thread = Thread(target=self._read, daemon=True)
        self.thread.start()

    def _read(self):
        deadline = 0.0
        interval = 1 / FRAME_RATE
        try:
            while not self.stopped:
                ok, image = self.capture.read()
                if not ok:
                    break
                # Drain faster webcams, but do not encode or run inference above 30 Hz.
                now = monotonic()
                if now + interval * 0.25 < deadline:
                    continue
                if now - deadline >= interval:
                    deadline = now
                deadline += interval
                if self.tracker:
                    self.tracker.submit(image)
                if image.shape[1] > 1280:
                    image = cv2.resize(image, (1280, round(image.shape[0] * 1280 / image.shape[1])))
                ok, frame = cv2.imencode(".jpg", image, [cv2.IMWRITE_JPEG_QUALITY, 88])
                if not ok:
                    break
                with self.condition:
                    self.latest = frame
                    self.condition.notify()
        finally:
            self.capture.release()
            with self.condition:
                self.stopped = True
                self.condition.notify_all()

    def take(self):
        with self.condition:
            self.condition.wait_for(lambda: self.stopped or self.latest is not None, timeout=3)
            frame, self.latest = self.latest, None
            return frame

    def close(self):
        self.stopped = True
        self.thread.join(timeout=2)


class LocalOnly(QWebEngineUrlRequestInterceptor):
    def __init__(self, origin, parent):
        super().__init__(parent)
        self.origin = origin

    def interceptRequest(self, info):
        url = info.requestUrl()
        if url.scheme() not in ("blob", "data") and not url.toString().startswith(self.origin):
            info.block(True)


def main(argv: list[str] | None = None, *, mode_id: str = "christmas_tree",
         title: str = "Christmas Tree", track_face: bool = False) -> None:
    configure_stdio_utf8()
    parser = argparse.ArgumentParser()
    parser.add_argument("--worker", action="store_true")
    parser.add_argument("--camera", type=int, default=0)
    parser.add_argument("--size", default="1280x720")
    parser.add_argument("--no-flip", action="store_true")
    parser.add_argument("--no-vcam", action="store_true")
    parser.add_argument("--skip-check", action="store_true")
    args = parser.parse_args(argv)
    if args.camera < 0 or not all(x.isdigit() for x in args.size.split("x")) or args.size.count("x") != 1:
        parser.error("Camera hoặc độ phân giải không hợp lệ")
    app = QApplication(["Mirra"])
    commands = Queue()
    if args.worker:
        start_stdin_listener(commands)
    emit(args.worker, "opening_camera")
    capture, first = open_camera(args.camera, args.size, preferred_fps=FRAME_RATE)
    if capture is None:
        emit(args.worker, "error", message="Không mở được camera.")
        emit(args.worker, "stopped", reason="error")
        return
    height, width = first.shape[:2]
    token = secrets.token_urlsafe()
    from .tracking import Tracker
    tracker = Tracker(track_face=track_face)
    source = LatestCamera(capture, tracker)
    server = serve_assets(Path(resolve_mode_assets_dir(mode_id)), token, source)
    origin = f"http://127.0.0.1:{server.server_port}/"
    view = QWebEngineView()
    page = QWebEnginePage(view)
    view.setPage(page)
    guard = LocalOnly(origin, page)
    page.profile().setUrlRequestInterceptor(guard)

    view.setWindowTitle(f"Mirra · {title}")
    view.resize(min(width, 960), round(min(width, 960) * height / width))
    QShortcut("Esc", view, activated=view.close)
    view.load(QUrl(f"{origin}index.html?width={width}&height={height}"
                   f"&mirror={int(not args.no_flip)}&vcam={int(not args.no_vcam)}#{token}"))
    view.show()
    started = monotonic()
    running = pending = False
    camera = None

    def fail(message):
        emit(args.worker, "error", message=str(message))
        if not args.worker:
            print(message)
        app.quit()

    def receive(value):
        nonlocal pending, running, camera
        pending = False
        if not view.isVisible() or not value:
            return
        if isinstance(value, str) and not value.startswith("data:image/jpeg;base64,"):
            fail(value)
            return
        try:
            if not args.no_vcam:
                value = base64.b64decode(value.partition(",")[2])
                import pyvirtualcam
                if camera is None:
                    camera = pyvirtualcam.Camera(width=width, height=height, fps=FRAME_RATE,
                                                 fmt=pyvirtualcam.PixelFormat.BGR)
                image = cv2.imdecode(np.frombuffer(value, np.uint8), cv2.IMREAD_COLOR)
                if image is None:
                    fail("Không đọc được khung hình camera ảo.")
                    return
                if image.shape[:2] != (height, width):
                    image = cv2.resize(image, (width, height))
                camera.send(image)
            if not running:
                running = True
                emit(args.worker, "running_vcam" if camera else "running_preview",
                     width=width, height=height, device=camera.device if camera else "")
        except Exception as exc:
            if args.worker:
                print(exc, flush=True)
            fail("Không thể phát camera ảo. Hãy kiểm tra trình điều khiển và thử lại.")

    def tick():
        nonlocal pending
        while not commands.empty():
            if commands.get_nowait() == "stop":
                app.quit()
                return
        if not running and monotonic() - started > 35:
            fail(f"Không khởi động được chế độ {title}. Hãy kiểm tra camera và tài nguyên.")
        elif not pending:
            pending = True
            page.runJavaScript(script, receive)

    script = "window.mirraError || " + ("window.mirraReady" if args.no_vcam else "window.mirraFrame?.()")
    timer = QTimer(view)
    timer.timeout.connect(tick)
    timer.start(150 if args.no_vcam else 12)
    try:
        app.exec()
    finally:
        timer.stop()
        if camera:
            camera.close()
        server.shutdown()
        server.server_close()
        source.close()
        tracker.close()
        emit(args.worker, "stopped", reason="exited")
