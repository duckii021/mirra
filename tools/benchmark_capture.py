"""Instrument the normal Mirra workers from the benchmark subprocess."""

import json
import math
import sys
import threading
import time
from contextlib import ExitStack
from pathlib import Path
from unittest.mock import patch

capture_clock = threading.local()


def event(metric, stamp=None, ms=None, **fields):
    print("@@EVENT:" + json.dumps({
        "type": "benchmark", "metric": metric, "stamp": time.perf_counter() if stamp is None else stamp,
        "ms": ms, **fields,
    }), flush=True)


class Capture:
    def __init__(self, capture, image, rate):
        self.capture, self.image, self.rate = capture, image, rate
        self.deadline = time.perf_counter()
        self.index = 0

    def read(self):
        import cv2

        if self.capture is not None:
            ok, frame = self.capture.read()
        else:
            self.deadline = max(self.deadline + 1 / self.rate, time.perf_counter())
            time.sleep(max(0, self.deadline - time.perf_counter()))
            shift = math.sin(self.index / 15) * self.image.shape[1] * .05
            frame = cv2.warpAffine(self.image, self.translation(shift), self.image.shape[1::-1],
                                   borderMode=cv2.BORDER_REPLICATE)
            self.index += 1
            ok = True
        if ok:
            capture_clock.stamp = time.perf_counter()
            event("capture", capture_clock.stamp)
        return ok, frame

    @staticmethod
    def translation(shift):
        import numpy as np

        return np.float32([[1, 0, shift], [0, 1, 0]])

    def get(self, prop):
        return self.capture.get(prop) if self.capture is not None else self.rate

    def release(self):
        if self.capture is not None:
            self.capture.release()


WEB_HOOK = """
(() => {
    const records = [];
    let stamp = -1, started, received;
    const drawImage = CanvasRenderingContext2D.prototype.drawImage;
    CanvasRenderingContext2D.prototype.drawImage = function(source, ...args) {
        if (this.canvas.id === "c" && source?.id === "cam") started = performance.now();
        return drawImage.call(this, source, ...args);
    };
    function wrap(name, observe) {
        let wrapped;
        Object.defineProperty(window, name, {configurable: true,
            get: () => wrapped,
            set(fn) {
                wrapped = (...args) => {
                    const start = performance.now();
                    const value = fn(...args);
                    observe(start, value, ...args);
                    return value;
                };
            }});
    }
    wrap("mirraDraw", start => {
        const camera = document.querySelector("#cam");
        records.push(["render", start, start - started]);
        if (stamp !== camera.currentTime)
            records.push(["unique", start, received === undefined ? null : start - received]);
        stamp = camera.currentTime;
    });
    wrap("mirraTracking", start => {
        received = start;
    });
    wrap("mirraFrame", (start, value) => {
        if (value) records.push(["jpeg", start, performance.now() - start]);
    });
    window.benchmarkDrain = () => [performance.now(), records.splice(0)];
})();
"""


def add_web_hooks(engine, stack):
    from PySide6.QtCore import QTimer
    from PySide6.QtWebEngineCore import QWebEngineScript

    class BenchmarkPage(engine.QWebEnginePage):
        def __init__(self, parent):
            super().__init__(parent)
            script = QWebEngineScript()
            script.setInjectionPoint(QWebEngineScript.InjectionPoint.DocumentCreation)
            script.setWorldId(QWebEngineScript.ScriptWorldId.MainWorld)
            script.setSourceCode(WEB_HOOK)
            self.scripts().insert(script)
            self.timer = QTimer(self)
            self.timer.timeout.connect(self.poll)
            self.timer.start(500)

        def poll(self):
            def record(value):
                if value:
                    now, rows = json.loads(value)
                    received = time.perf_counter()
                    for metric, stamp, duration in rows:
                        event(metric, received - (now - stamp) / 1000, duration, timeline=stamp / 1000)

            self.runJavaScript("JSON.stringify(window.benchmarkDrain?.())", record)

    stack.enter_context(patch.object(engine, "QWebEnginePage", BenchmarkPage))


def add_inference_hooks(stack):
    from mediapipe.tasks.python import vision

    def timed(original, metric):
        def measure(detector, *args, **kwargs):
            start = time.perf_counter()
            result = original(detector, *args, **kwargs)
            event(metric, ms=(time.perf_counter() - start) * 1000)
            return result
        return measure

    for name, cls, method in (
        ("face", vision.FaceLandmarker, "detect_for_video"),
        ("hand", vision.HandLandmarker, "detect_for_video"),
        ("pose", vision.PoseLandmarker, "detect_for_video"),
        ("segment", vision.ImageSegmenter, "segment_for_video"),
    ):
        stack.enter_context(patch.object(cls, method, timed(getattr(cls, method), name)))


def run(mode, scenario, size, index, rate, fixture):
    import cv2
    import pyvirtualcam
    from mirra.modes import get_mode

    if mode in ("christmas_tree", "snowman"):
        from mirra.core.web_camera import engine
    elif mode == "fog_mirror":
        from mirra.modes.fog_mirror import engine
    else:
        from mirra.modes.reaction import engine

    original_open = engine.open_camera
    image = None
    if fixture:
        image = cv2.imread(fixture)
        if image is None:
            raise ValueError(f"Cannot decode image {fixture}")
        image = cv2.resize(image, tuple(map(int, size.split("x"))))

    def open_camera(*args, **kwargs):
        if image is not None:
            return Capture(None, image, rate), image
        capture, first = original_open(*args, **kwargs)
        return (Capture(capture, None, rate), first) if capture is not None else (None, None)

    original_show = cv2.imshow

    def show(title, frame):
        original_show(title, frame)
        event("render")
        if mode == "reaction" and hasattr(capture_clock, "stamp"):
            event("capture_to_render", ms=(time.perf_counter() - capture_clock.stamp) * 1000)

    original_send = pyvirtualcam.Camera.send

    def send(camera, frame):
        start = time.perf_counter()
        original_send(camera, frame)
        event("send", ms=(time.perf_counter() - start) * 1000)

    with ExitStack() as stack:
        add_inference_hooks(stack)
        stack.enter_context(patch.object(engine, "open_camera", open_camera))
        stack.enter_context(patch.object(cv2, "imshow", show))
        stack.enter_context(patch.object(pyvirtualcam.Camera, "send", send))
        if mode in ("christmas_tree", "snowman"):
            add_web_hooks(engine, stack)
            original_encode = cv2.imencode

            def encode(*args, **kwargs):
                start = time.perf_counter()
                result = original_encode(*args, **kwargs)
                event("input_jpeg", ms=(time.perf_counter() - start) * 1000)
                return result

            stack.enter_context(patch.object(cv2, "imencode", encode))
        elif mode == "fog_mirror":
            from mirra.modes.fog_mirror.renderer import FogRenderer

            original_render = FogRenderer.render

            def compose(renderer, frame, captured_at):
                start = time.perf_counter()
                result = original_render(renderer, frame, captured_at)
                event("compose", ms=(time.perf_counter() - start) * 1000)
                event("capture_to_compose", ms=(time.monotonic() - captured_at) * 1000)
                event("readback", ms=renderer.gpu.readback_ms)
                return result

            stack.enter_context(patch.object(FogRenderer, "render", compose))
        args = ["--worker", "--camera", index, "--size", size, "--skip-check"]
        if mode == "reaction":
            args.append("--no-calibration")
        if scenario == "preview":
            args.append("--no-vcam")
        get_mode(mode).run_cli(args)


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    mode, scenario, size, index, rate, *fixture = sys.argv[1:]
    run(mode, scenario, size, index, float(rate), fixture[0] if fixture else None)
