import numpy as np

from mirra.modes.fog_mirror.config import FogConfig, validate_patch
from mirra.modes.fog_mirror.mask import FogMask
from mirra.modes.fog_mirror.gestures import GestureSample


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
