import numpy as np
import pytest

from mirra.modes.fog_mirror.preview import Preview


@pytest.mark.parametrize('window', [(960, 540), (0, 0), (1280, 720)])
def test_same_aspect_or_minimized_avoids_copy(window):
    frame = np.zeros((720, 1280, 3), np.uint8)
    assert Preview().fit(frame, *window) is frame


@pytest.mark.parametrize('source,window', [
    ((1280, 720), (720, 720)),
    ((1280, 720), (1000, 400)),
    ((640, 480), (1920, 1080)),
    ((1280, 720), (3840, 2400)),
    ((1280, 720), (420, 1440)),
])
def test_visible_area_preserves_geometry_and_reuses_padding(source, window):
    w, h = source
    width, height = window
    frame = np.full((h, w, 3), 255, np.uint8)
    display = Preview()
    canvas = display.fit(frame, width, height)
    ch, cw = canvas.shape[:2]
    xs = np.flatnonzero(canvas[ch // 2, :, 0])
    ys = np.flatnonzero(canvas[:, cw // 2, 0])
    aspect = (len(xs) * width / cw) / (len(ys) * height / ch)
    assert aspect == pytest.approx(w / h, rel=.003)
    assert abs(xs[0] - (cw - 1 - xs[-1])) <= 1
    assert abs(ys[0] - (ch - 1 - ys[-1])) <= 1
    assert np.all(frame == 255)
    assert display.fit(np.zeros_like(frame), width, height) is canvas
    assert not canvas.any()
