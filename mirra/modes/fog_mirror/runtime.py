"""Latest-frame camera/inference and microphone services with bounded storage."""
import queue
import threading
import time

import cv2


class LatestCapture:
    def __init__(self, cap, first):
        self.cap = cap
        self._lock = threading.Lock()
        self._value = (first, time.monotonic(), 0, '')
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._run, daemon=True, name='Fog webcam')
        self._thread.start()

    def _run(self):
        sequence = 0
        try:
            while not self._stop.is_set():
                ok, frame = self.cap.read()
                if not ok or frame is None:
                    raise RuntimeError('Webcam ngừng trả khung hình.')
                sequence += 1
                with self._lock:
                    self._value = (frame, time.monotonic(), sequence, '')
        except Exception as error:
            with self._lock:
                self._value = (*self._value[:3], str(error))
        finally:
            self.cap.release()

    def latest(self):
        with self._lock:
            return self._value

    def close(self) -> None:
        self._stop.set()
        self._thread.join(timeout=2)


class Inference:
    def __init__(self, paths: dict):
        self._condition = threading.Condition()
        self._pending = None
        self._output = ([], None, -1)
        self._closed = False
        self.error = ''
        self.ready = threading.Event()
        self._thread = threading.Thread(target=self._run, args=(paths,), daemon=True, name='Fog inference')
        self._thread.start()

    def _run(self, paths):
        detector = None
        try:
            from .tracking import Detectors
            detector = Detectors(paths)
            self.ready.set()
            while True:
                with self._condition:
                    self._condition.wait_for(lambda: self._closed or self._pending is not None)
                    if self._closed: break
                    image, timestamp, sequence = self._pending
                    self._pending = None
                hands, mouth = detector.detect(cv2.cvtColor(image, cv2.COLOR_BGR2RGB), timestamp)
                with self._condition:
                    self._output = (hands, mouth, sequence)
        except Exception as error:
            self.error = str(error)
            self.ready.set()
        finally:
            if detector is not None: detector.close()

    def submit(self, frame, timestamp, sequence):
        with self._condition:
            self._pending = (frame, timestamp, sequence)
            self._condition.notify()

    def latest(self):
        with self._condition:
            return self._output

    def close(self) -> None:
        with self._condition:
            self._closed = True
            self._pending = None
            self._condition.notify()
        self._thread.join(timeout=3)


class AudioService:
    """Audio stream operations cannot stall the rendering/command thread."""
    def __init__(self, device):
        from .audio import AudioSample
        self._sample = AudioSample(0, .004, 0, False, 'Đang mở micro…')
        self._lock = threading.Lock()
        self._commands = queue.Queue(maxsize=4)
        self._closed = threading.Event()
        self._thread = threading.Thread(target=self._run, daemon=True, name='Fog microphone')
        self._thread.start()
        self.set_device(device)

    def _request(self, operation, value=None):
        if self._closed.is_set(): return
        try:
            self._commands.put_nowait((operation, value))
        except queue.Full:
            try: self._commands.get_nowait()
            except queue.Empty: pass
            self._commands.put_nowait((operation, value))

    def set_device(self, device): self._request('device', device)

    def remeasure(self): self._request('remeasure')

    def _run(self):
        from .audio import AudioMeter, AudioSample
        meter = AudioMeter()
        try:
            while not self._closed.is_set():
                try:
                    operation, value = self._commands.get(timeout=.05)
                    if operation == 'device': meter.start(value)
                    elif operation == 'remeasure': meter.remeasure()
                except queue.Empty:
                    pass
                with self._lock:
                    self._sample = meter.latest()
        except Exception as error:
            with self._lock:
                self._sample = AudioSample(0, .004, time.monotonic(), False, str(error))
        finally:
            meter.close()

    def latest(self):
        from .audio import AudioSample
        with self._lock:
            value = self._sample
        if time.monotonic() - value.timestamp_s > 1.5 and value.ready:
            return AudioSample(0, value.floor, value.timestamp_s, False, 'Micro không còn dữ liệu mới.')
        return value

    def close(self):
        self._closed.set()
        self._thread.join(timeout=2)
