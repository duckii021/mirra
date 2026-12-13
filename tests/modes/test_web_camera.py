from http.client import HTTPConnection
from pathlib import Path
import struct
import shutil
import subprocess

import cv2
import numpy as np
import pytest

from mirra.core.paths import resolve_mode_assets_dir
from mirra.modes import get_mode


@pytest.mark.skipif(not shutil.which("node"), reason="Node.js is needed for the canvas interaction test")
def test_hand_controls_with_real_ornament_lanes():
    subprocess.run(["node", str(Path(__file__).with_name("christmas_hand.mjs"))], check=True, timeout=10)


@pytest.mark.parametrize(("mode_id", "title"), [("christmas_tree", "Christmas Tree"), ("snowman", "Snowman")])
def test_canvas_mode_content(mode_id, title):
    mode = get_mode(mode_id)
    assert mode.name == title
    assert not mode.supports_calibration
    content = mode.load_qt_content()
    assert [item["actionId"] for item in content["actions"]] == ["preview", "vcam"]
    assert content["actions"][1]["title"] == "Camera Ảo"


@pytest.mark.parametrize("mode_id", ["christmas_tree", "snowman"])
def test_loopback_frames_and_assets(mode_id):
    from mirra.core.web_camera.server import serve_assets

    class FakeTracker:
        result = (b'{"seq":5}', bytes(256 * 144))

    class Capture:
        tracker = FakeTracker()

        def take(self):
            return cv2.imencode(".jpg", np.zeros((8, 8, 3), dtype=np.uint8))[1]

    root = Path(resolve_mode_assets_dir(mode_id))
    server = serve_assets(root, "secret", Capture())
    connection = HTTPConnection(*server.server_address, timeout=3)
    headers = {"X-Mirra": "secret"}

    def request(path, auth=None):
        connection.request("GET", path, headers=auth or {})
        response = connection.getresponse()
        return response.status, response.read()

    try:
        for asset in ("index.html", "entry.js", "host.js", "camera.js", "tracking.js"):
            assert request("/" + asset)[0] == 200
        assert request("/assets/Snowman-C_wjyd0A.js")[0] == (200 if mode_id == "snowman" else 404)
        assert request("/branches.js")[0] == (200 if mode_id == "christmas_tree" else 404)
        assert request("/../README.md")[0] == 404
        assert request("/live")[0] == 403
        status, packet = request("/live", auth=headers)
        meta_size, mask_size = struct.unpack_from("<II", packet)
        assert packet[8:8 + meta_size] == FakeTracker.result[0]
        assert mask_size == 256 * 144
        jpeg = packet[8 + meta_size + mask_size:]
        assert status == 200 and jpeg.startswith(b"\xff\xd8")
    finally:
        connection.close()
        server.shutdown()
        server.server_close()


@pytest.mark.parametrize(("rate", "last"), [(30, 120), (60, 120), (90, 40)])
def test_latest_camera_discards_backlog(monkeypatch, rate, last):
    from mirra.core.web_camera.engine import LatestCamera

    class Capture:
        count = 0
        released = False

        def read(self):
            self.count += 1
            return self.count <= 3, np.full((8, 8, 3), self.count * 40, dtype=np.uint8)

        def release(self):
            self.released = True

    capture = Capture()
    monkeypatch.setattr("mirra.core.web_camera.engine.monotonic", lambda: 10 + capture.count / rate)
    source = LatestCamera(capture)
    source.thread.join(timeout=2)
    assert capture.released
    assert cv2.imdecode(source.take(), cv2.IMREAD_COLOR).mean() == last
    assert source.take() is None
    source.close()


@pytest.mark.parametrize("response", ["accepted", "rejected", "wrong_size", "read_failed"])
def test_preview_requests_30_fps_without_losing_camera(monkeypatch, response):
    from mirra.core.camera import open_camera

    opened = []

    class Capture:
        fast = released = False

        def __init__(self, *args):
            opened.append(self)

        def isOpened(self):
            return True

        def set(self, key, value):
            if key == cv2.CAP_PROP_FPS:
                assert value == 30
                self.fast = True
                return response != "rejected"
            return True

        def get(self, key):
            return 30

        def read(self):
            if self.fast and response == "read_failed":
                return False, None
            width = 16 if self.fast and response == "wrong_size" else 32
            return True, np.zeros((24, width, 3), dtype=np.uint8)

        def release(self):
            self.released = True

    monkeypatch.setattr(cv2, "VideoCapture", Capture)
    capture, frame = open_camera(0, "32x24", preferred_fps=30)
    assert frame.shape == (24, 32, 3)
    assert capture.fast == (response == "accepted")
    assert not capture.released
    assert all(c.released for c in opened[:-1])
