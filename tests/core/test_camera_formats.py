import numpy as np

from mirra.core import camera


def test_probe_rejects_silent_substitution_and_releases(monkeypatch):
    opened = []
    class Capture:
        def __init__(self, *args):
            self.width, self.height, self.released = 640, 480, False
            opened.append(self)
        def isOpened(self): return True
        def set(self, key, value):
            if key == camera.cv2.CAP_PROP_FRAME_WIDTH: self.width = value
            if key == camera.cv2.CAP_PROP_FRAME_HEIGHT: self.height = value
        def read(self):
            shape = (720, 1280) if self.width == 1280 else (480, 640)
            return True, np.zeros((*shape, 3), np.uint8)
        def release(self): self.released = True
    monkeypatch.setattr(camera.cv2, 'VideoCapture', Capture)
    formats = camera.probe_camera_formats(0, [camera.CameraFormat(1280, 720), camera.CameraFormat(3840, 2160)])
    assert formats == [camera.CameraFormat(1280, 720)]
    assert all(cap.released for cap in opened)


def test_probe_releases_on_read_error(monkeypatch):
    released = []
    class Capture:
        def __init__(self, *args): pass
        def isOpened(self): return True
        def set(self, *args): pass
        def read(self): raise RuntimeError('camera removed')
        def release(self): released.append(True)
    monkeypatch.setattr(camera.cv2, 'VideoCapture', Capture)
    assert camera.probe_camera_formats(0, [camera.CameraFormat(640, 480)]) == []
    assert released
