import time
import cv2
import numpy as np

from mirra.modes.fog_mirror.capture import PngWriter


def test_png_has_exact_dimensions_and_owned_snapshot(tmp_path):
    writer = PngWriter()
    frame = np.full((48, 64, 3), (10, 20, 30), np.uint8)
    path = tmp_path / 'output.png'
    try:
        assert writer.submit('one', frame, path)
        frame[:] = 0
        deadline = time.monotonic() + 5
        events = []
        while not events and time.monotonic() < deadline:
            events = writer.results()
            time.sleep(.01)
        assert events[0]['type'] == 'command_done'
        output = cv2.imread(str(path))
        assert output.shape == (48, 64, 3)
        assert output[0, 0].tolist() == [10, 20, 30]
    finally:
        writer.close()


def test_write_error_reports_failure_and_stays_alive(tmp_path):
    writer = PngWriter()
    occupied = tmp_path / 'file'
    occupied.write_text('occupied')
    try:
        assert writer.submit('bad', np.zeros((4, 4, 3), np.uint8), occupied / 'out.png')
        deadline = time.monotonic() + 5
        events = []
        while not events and time.monotonic() < deadline:
            events = writer.results()
            time.sleep(.01)
        assert events[0]['type'] == 'command_error'
        assert writer.submit('good', np.zeros((4, 4, 3), np.uint8), tmp_path / 'good.png')
    finally:
        writer.close()
