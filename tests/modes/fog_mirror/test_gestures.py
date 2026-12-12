import numpy as np
import json
from pathlib import Path

from mirra.modes.fog_mirror.config import FogConfig
from mirra.modes.fog_mirror.gestures import GestureEngine
from mirra.modes.fog_mirror.tracking import HandTracker, TrackedHand


def open_palm():
    p = landmarks()
    p[4, :2] = [.18, .60]
    return p


def landmarks(fist=False, extended_thumb=False):
    p = np.full((21, 3), .5)
    p[0, :2] = [.5, .9]
    for base, pip, tip, x in [(5, 6, 8, .4), (9, 10, 12, .5), (13, 14, 16, .6), (17, 18, 20, .7)]:
        p[base, :2] = [x, .65]
        p[pip, :2] = [x, .5]
        p[tip, :2] = [x, .7 if fist else .3]
    p[3, :2] = [.35, .7]
    p[4, :2] = [.42, .68] if fist else [.41, .30]
    if extended_thumb: p[4, :2] = [.1, .65]
    return p


def hand(p, ident=1):
    return TrackedHand(ident, p, 'Left', 0.)



def pointer():
    p = landmarks(fist=True)
    p[8, :2] = [.4, .3]
    return p


def test_second_palm_stops_fog_and_both_palms_can_wipe():
    engine = GestureEngine()
    a, b = hand(open_palm()), hand(open_palm(), 2)

    def states(t, hands):
        return [s.state for s in engine.update(hands, t, FogConfig()) if s.state != 'lost']

    assert states(0, [a]) == ['idle']
    assert states(.15, [a]) == ['idle']
    assert states(.31, [a]) == ['fog']
    assert states(.32, [a, b]) == ['idle', 'idle']
    assert states(.43, [b, a]) == ['wipe', 'wipe']
    assert states(.46, [a]) == ['idle']
    assert states(.61, [a]) == ['idle']
    assert states(.77, [a]) == ['fog']


def test_brief_loss_does_not_refog_or_join_wipe_paths():
    engine = GestureEngine()
    both = [hand(open_palm()), hand(open_palm(), 2)]
    config = FogConfig(fog_delay_ms=100, fog_guard_ms=300)
    engine.update(both, 0, config)
    assert all(s.state == 'wipe' for s in engine.update(both, .11, config))
    for t, hands in [(.15, both[:1]), (.3, both[:1]), (.34, both)]:
        assert all(s.state in ('idle', 'lost') for s in engine.update(hands, t, config))
    assert all(s.state == 'wipe' and not s.continuous for s in engine.update(both, .46, config))


def test_pointer_uses_tip_and_lifts_immediately_without_connecting_strokes():
    engine = GestureEngine()
    p = pointer()
    def sample(points, t):
        return engine.update([hand(points)], t, FogConfig())[0]
    assert sample(p, 0).state == 'idle'
    assert sample(p, .099).state == 'idle'
    first = sample(p, .1)
    assert first.state == 'draw' and not first.continuous
    np.testing.assert_allclose(first.position, p[8, :2])
    assert sample(p, .13).continuous
    assert sample(landmarks(fist=True), .14).state == 'idle'
    assert sample(p, .16).state == 'idle'
    assert engine.update([], .20, FogConfig())[0].state == 'lost'
    assert sample(p, .24).state == 'idle'
    assert sample(p, .32).state == 'idle'
    resumed = sample(p, .35)
    assert resumed.state == 'draw' and not resumed.continuous


def test_slightly_angled_pointer_and_relaxed_ring_finger_write():
    p = pointer()
    p[8, 1] = .45
    p[16, 1] = .47
    engine = GestureEngine()
    engine.update([hand(p)], 0, FogConfig())
    assert engine.update([hand(p)], .1, FogConfig())[0].state == 'draw'


def toward_camera():
    # In the image the fingertip overlaps its knuckle. Depth distinguishes a fist.
    points = landmarks(fist=True)
    points[5:9, :2] = [.4, .65]
    world = points.copy()
    world[5:9, 2] = [0, -.12, -.20, -.27]
    return TrackedHand(1, points, 'Left', 0., world)


def test_camera_facing_pointer_uses_3d_bones_and_lifts_on_real_curl():
    h = toward_camera()
    engine = GestureEngine()
    assert engine.update([h], 0, FogConfig())[0].state == 'idle'
    sample = engine.update([h], .1, FogConfig())[0]
    assert sample.state == 'draw'
    np.testing.assert_allclose(sample.position, h.landmarks[8, :2])
    h.world[7:9, 2] = [-.06, -.01]
    assert engine.update([h], .13, FogConfig())[0].state == 'idle'


def test_camera_facing_two_extended_fingers_do_not_write():
    h = toward_camera()
    h.world[9:13] = h.world[5:9] + [.10, 0., 0.]
    engine = GestureEngine()
    engine.update([h], 0, FogConfig())
    assert engine.update([h], .15, FogConfig())[0].state == 'idle'


def test_slow_camera_with_uninterrupted_tracking_still_writes_a_line():
    engine = GestureEngine()
    engine.update([toward_camera()], -.125, FogConfig())
    for i in range(4):
        h = toward_camera()
        h.landmarks[:, 0] += i * .02
        sample = engine.update([h], i * .125, FogConfig())[0]
        assert sample.state == 'draw' and sample.continuous == (i > 0)


def test_dropout_holds_ink_then_rejoins_only_nearby_same_hand():
    from mirra.modes.fog_mirror.mask import FogMask
    config = FogConfig(brush_radius=2)
    for offset, ident, time_s, join in [(.05, 1, .07, True), (.13, 1, .07, False),
                                        (.05, 2, .07, False), (.05, 1, .18, False)]:
        engine = GestureEngine()
        mask = FogMask((640, 480), config)
        mask.refill()
        p = pointer()
        engine.update([hand(p)], -.1, config)
        mask.apply_gestures(engine.update([hand(p)], 0, config), .03)
        before = mask.plane.copy()
        mask.apply_gestures(engine.update([], .033, config), .033)
        np.testing.assert_array_equal(before, mask.plane)
        p[:, 0] += offset
        samples = engine.update([hand(p, ident)], time_s, config)
        sample = next(s for s in samples if s.id == ident)
        if not join:
            assert sample.state == 'idle'
            samples = engine.update([hand(p, ident)], time_s + .11, config)
            sample = next(s for s in samples if s.id == ident)
        assert sample.state == 'draw'
        assert sample.continuous == join
        mask.apply_gestures(samples, .03)
        assert bool(mask.plane[144, 272] == 0) == join
        assert mask.plane[144, round(sample.position[0] * 640)] == 0


def test_fist_ok_sign_v_and_partial_hand_rest():
    reference = json.loads((Path(__file__).parent / 'fixtures/reference_hands.json').read_text())
    victory = pointer()
    victory[12, 1] = .3
    partial = open_palm()
    partial[20, 1] = .7
    for p in [victory, partial, landmarks(fist=True, extended_thumb=True),
              *[np.array(data) for data in reference.values()]]:
        engine = GestureEngine()
        for t in (0, .15, .3, .45):
            assert engine.update([hand(p)], t, FogConfig())[0].state == 'idle'


def test_gesture_toggles_and_custom_delays():
    engine = GestureEngine()
    both = [hand(open_palm()), hand(open_palm(), 2)]
    for t in (0, .15, .3, .45):
        assert all(s.state == 'idle' for s in engine.update(both, t, FogConfig(wipe_enabled=False)))
    engine = GestureEngine()
    for t in (0, .15, .3, .45):
        assert engine.update(both[:1], t, FogConfig(auto_fog=False))[0].state == 'idle'
    assert engine.update([hand(pointer())], .5, FogConfig(draw_enabled=False))[0].state == 'idle'


def test_hands_reordered_keep_ids_and_act_independently():
    tracker = HandTracker()
    p, q = pointer(), open_palm()
    q[:, 0] -= .3
    first = tracker.update([(p, 'Left'), (q, 'Right')], 0)
    second = tracker.update([(q, 'Right'), (p, 'Left')], .05)
    assert first[0].id == second[1].id and first[1].id == second[0].id
    engine = GestureEngine()
    engine.update(first, 0, FogConfig())
    for t in (.12, .24, .36):
        assert {s.state for s in engine.update(second, t, FogConfig())} == {'draw', 'idle'}


def test_crossing_hands_with_uncertain_labels_follow_motion():
    tracker = HandTracker()
    p = landmarks()
    def shifted(delta):
        result = p.copy()
        result[:, 0] += delta
        return result
    first = tracker.update([(shifted(-.25), ''), (shifted(.25), '')], 0.)
    tracker.update([(shifted(-.05), ''), (shifted(.05), '')], .05)
    crossed = tracker.update([(shifted(.10), ''), (shifted(-.10), '')], .10)
    assert crossed[0].id == first[0].id
    assert crossed[1].id == first[1].id
