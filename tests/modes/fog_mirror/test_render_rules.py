import numpy as np

from mirra.modes.fog_mirror.config import FogConfig, validate_patch
from mirra.modes.fog_mirror.mask import FogMask
from mirra.modes.fog_mirror.gestures import GestureSample


def test_undo_complete_strokes_preserves_later_fog_and_wipes():
    mask, expected = [FogMask((320, 240), FogConfig(), seed=7) for _ in range(2)]
    for target in (mask, expected):
        target.refill()
        target.apply_gestures([GestureSample(1, 'draw', (.25, .5), .1, False)], .03)
    mask.apply_gestures([GestureSample(1, 'draw', (.4, .5), .1, False)], .03)
    mask.apply_gestures([GestureSample(1, 'gap', (.4, .5), 0, False)], .03)
    mask.apply_gestures([GestureSample(1, 'draw', (.6, .5), .1, True)], .03)
    for target in (mask, expected):
        target.add_fog(.6, (.5, .5))
        target.apply_gestures([GestureSample(1, 'fog', (.5, .5), .1, False)], .03)
        target.apply_gestures([GestureSample(1, 'wipe', (.4, .5), .1, False)], .03)
        target.apply_gestures([GestureSample(1, 'wipe', (.6, .5), .1, True)], .03)
    assert mask.undo()
    np.testing.assert_allclose(mask.plane, expected.plane)
    assert mask.undo() and expected.undo()
    np.testing.assert_allclose(mask.plane, expected.plane)
    assert not mask.undo()


def test_undo_while_pointing_waits_for_new_stroke_and_reset_clears_history():
    mask = FogMask((320, 240), FogConfig())
    mask.refill()
    start = mask.plane.copy()
    for reset in (mask.clear, mask.refill):
        mask.refill()
        mask.apply_gestures([GestureSample(1, 'draw', (.3, .5), .1, False)], .03)
        assert mask.undo()
        mask.apply_gestures([GestureSample(1, 'draw', (.4, .5), .1, True)], .03)
        np.testing.assert_equal(mask.plane, start)
        mask.apply_gestures([GestureSample(1, 'draw', (.5, .5), .1, False)], .03)
        assert mask.plane.min() == 0
        reset()
        assert not mask.undo()


def test_clear_refill_and_config_do_not_discard_strokes():
    mask = FogMask((640, 480), FogConfig())
    assert mask.plane.max() == 0
    mask.refill()
    initial = mask.plane.copy()
    mask.apply_gestures([GestureSample(1, 'draw', (.5, .5), .2, False)], .03)
    assert mask.plane.min() == 0
    drawn = mask.plane.copy()
    mask.configure(validate_patch(FogConfig(), {'density': 0}))
    np.testing.assert_equal(mask.plane, drawn)
    mask.clear()
    assert mask.plane.max() == 0
    mask.refill()
    np.testing.assert_equal(mask.plane, initial)


def test_wipe_is_distance_based_and_lost_hand_does_not_erase():
    mask = FogMask((640, 480), FogConfig())
    mask.refill()
    start = mask.plane.copy()
    sample = GestureSample(1, 'wipe', (.3, .5), .1, False)
    for _ in range(10): mask.apply_gestures([sample], .03)
    np.testing.assert_equal(mask.plane, start)
    mask.apply_gestures([GestureSample(1, 'wipe', (.55, .5), .1, True)], .03)
    assert mask.plane.mean() < start.mean()
    after = mask.plane.copy()
    for _ in range(5): mask.apply_gestures([GestureSample(1, 'lost', (.55, .5), .1, False)], .03)
    np.testing.assert_equal(mask.plane, after)


def test_breath_adds_soft_fog_after_clear():
    mask = FogMask((640, 480), FogConfig(), seed=1)
    mask.clear()
    mask.add_fog(1., (.5, .5))
    assert 0 < mask.plane.max() <= 1
    assert mask.plane.std() > 0


def test_slow_wipe_accumulates_subthreshold_motion():
    mask = FogMask((640, 480), FogConfig())
    mask.refill()
    before = mask.plane.mean()
    for i in range(201):
        mask.apply_gestures([GestureSample(1, 'wipe', (.3 + i * .001, .5), .1, i > 0)], .01)
    assert mask.plane.mean() < before - .001


def test_one_palm_covers_the_whole_frame_gradually_at_any_rate():
    palms = [GestureSample(i, 'fog', (x, .5), .15, False) for i, x in enumerate((.3, .7))]
    for fps in (15, 30, 60):
        mask = FogMask((96, 64), FogConfig())
        mask.apply_gestures(palms, .05)
        assert not mask.plane.any()
        for _ in range(fps):
            mask.apply_gestures(palms[:1], 1 / fps)
        assert 0 < mask.plane.min() <= mask.plane.max() < 1
        if fps == 15:
            reference = mask.plane.copy()
        np.testing.assert_allclose(mask.plane, reference, atol=.001)
        for _ in range(fps * 4):
            mask.apply_gestures(palms[:1], 1 / fps)
        assert reference.max() < mask.plane.min() <= mask.plane.max() <= 1


def test_open_palm_ignores_jitter_but_a_short_sweep_wipes():
    mask = FogMask((640, 480), FogConfig())
    mask.refill()
    before = mask.plane.copy()
    for i in range(50):
        x = .5 + (i % 2) * .003
        mask.apply_gestures([GestureSample(1, 'wipe', (x, .5), .2, i > 0)], .03)
    np.testing.assert_equal(mask.plane, before)
    mask.apply_gestures([GestureSample(1, 'wipe', (.55, .5), .2, True)], .03)
    assert mask.plane.min() < before.min()
