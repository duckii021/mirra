from types import SimpleNamespace
import numpy as np
import cv2
from mirra.modes.reaction import engine as reaction_engine
from mirra.modes.reaction.calibration import Baseline


def test_decide_spin_and_open_mouth():
    pose, _ = reaction_engine.decide(face=None, hands=[], body=None, tongue=0.0, gesture=0.0, m={})
    assert pose == "spin"

    fake_face = SimpleNamespace(
        w=100.0,
        h=120.0,
        eye_y=40.0,
        top=np.array([50.0, 10.0]),
        nose=np.array([50.0, 50.0]),
        mouth=np.array([50.0, 80.0]),
    )
    m = {
        "jaw": 0.70,
        "z_jaw": 10.0,
        "sneer": 0.01,
        "z_sneer": 0.2,
        "z_brow": 0.0,
        "z_frown": 0.0,
        "z_lip": 0.0,
        "squint": 0.05,
        "z_squint": 0.1,
        "turn": 0.02,
        "z_disgust": 0.4,
    }
    pose2, _ = reaction_engine.decide(face=fake_face, hands=[], body=None, tongue=0.0, gesture=0.0, m=m)
    assert pose2 == "open_mouth"


def test_hud_outline_follows_the_same_glyphs_as_foreground():
    frame = np.full((160, 1280, 3), 140, np.uint8)
    reaction_engine.draw_hud(frame, None, None, {}, None, [], None, Baseline())
    black = np.all(frame == 0, axis=2)
    colored = (frame.max(axis=2) != frame.min(axis=2)).astype(np.uint8)
    near_text = cv2.dilate(colored, np.ones((5, 5), np.uint8)) > 0
    assert black.any(), "HUD still needs an outline for contrast"
    assert not np.any(black & ~near_text), "Outline has drifted into a second text layer"


def test_hud_clips_to_small_preview_frames():
    frame = np.full((32, 100, 3), 140, np.uint8)
    reaction_engine.draw_hud(frame, None, None, {}, None, [], None, Baseline())
    assert frame.shape == (32, 100, 3)
    assert np.any(frame != 140)


def test_preview_window_title_is_safe_for_windows_highgui():
    assert reaction_engine.WINDOW_TITLE.isascii()
    assert reaction_engine.WINDOW_TITLE.startswith("Mirra - Reaction")
