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


def test_full_open_palm_requires_hold_and_stops_immediately_on_fist():
    engine = GestureEngine()
    p = open_palm()
    assert activate(engine, p).state == 'idle'
    assert engine.update([hand(p)], .13, FogConfig())[0].state == 'fog'
    assert engine.update([hand(landmarks(fist=True))], .14, FogConfig())[0].state == 'idle'
    assert engine.update([hand(landmarks(fist=True))], .17, FogConfig())[0].state == 'wipe'


def test_partial_open_hand_cannot_create_fog_and_loss_stops_fog():
    p = open_palm()
    p[20, 1] = .7
    engine = GestureEngine()
    engine.update([hand(p)], 0, FogConfig())
    assert engine.update([hand(p)], .2, FogConfig())[0].state == 'idle'
    engine.update([hand(open_palm())], .3, FogConfig())
    assert engine.update([hand(open_palm())], .45, FogConfig())[0].state == 'fog'
    assert engine.update([], .46, FogConfig())[0].state == 'lost'


def test_fog_source_respects_toggle_and_other_hand_writing_or_wiping():
    from dataclasses import replace
    from mirra.modes.fog_mirror.gestures import GestureSample, fog_source
    palm = GestureSample(1, 'fog', (.4, .5), .2, True)
    assert fog_source([palm], FogConfig()) == (.4, .5)
    assert fog_source([palm], replace(FogConfig(), auto_fog=False)) is None
    for state in ('draw', 'wipe'):
        assert fog_source([palm, GestureSample(2, state, (.6, .5), .2, True)], FogConfig()) is None


def test_user_reference_ok_and_fist_activate_within_one_camera_interval():
    reference = json.loads((Path(__file__).parent / 'fixtures/reference_hands.json').read_text())
    for name, state in [('ok', 'draw'), ('fist', 'wipe')]:
        engine = GestureEngine()
        pose = np.array(reference[name])
        engine.update([hand(pose)], 0., FogConfig())
        assert engine.update([hand(pose)], .02, FogConfig())[0].state == state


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


def activate(engine, p):
    engine.update([hand(p)], 0., FogConfig())
    return engine.update([hand(p)], .05, FogConfig())[0]


def test_pinch_enters_and_releases_with_hysteresis():
    engine = GestureEngine()
    p = landmarks()
    assert activate(engine, p).state == 'draw'
    p[4, 0] = p[8, 0] + .09
    assert engine.update([hand(p)], .08, FogConfig())[0].state == 'draw'
    p[4, 0] = .1
    engine.update([hand(p)], .12, FogConfig())
    assert engine.update([hand(p)], .18, FogConfig())[0].state == 'idle'


def test_full_fist_beats_pinch_and_extended_thumb_does_not_wipe():
    assert activate(GestureEngine(), landmarks(fist=True)).state == 'wipe'
    assert activate(GestureEngine(), landmarks(fist=True, extended_thumb=True)).state == 'idle'


def test_missing_hand_stops_erasure_and_reacquisition_starts_stroke():
    engine = GestureEngine()
    p = landmarks()
    activate(engine, p)
    lost = engine.update([], .08, FogConfig())
    assert not any(sample.state in ('draw', 'wipe') for sample in lost)
    p[:, 0] += .3
    assert not engine.update([hand(p)], .12, FogConfig())[0].continuous


def test_hands_reordered_keep_ids_and_act_independently():
    tracker = HandTracker()
    p, q = landmarks(), landmarks(fist=True)
    q[:, 0] -= .3
    first = tracker.update([(p, 'Left'), (q, 'Right')], 0)
    second = tracker.update([(q, 'Right'), (p, 'Left')], .05)
    assert first[0].id == second[1].id and first[1].id == second[0].id
    engine = GestureEngine()
    engine.update(first, 0, FogConfig())
    assert {s.state for s in engine.update(second, .05, FogConfig())} == {'draw', 'wipe'}


def test_ambiguous_closed_hand_does_not_leave_a_writing_dot():
    engine = GestureEngine()
    activate(engine, landmarks())
    sample = engine.update([hand(landmarks(fist=True, extended_thumb=True))], .07, FogConfig())[0]
    assert sample.state == 'idle'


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


def test_pinch_with_other_three_fingers_folded_still_writes():
    engine = GestureEngine()
    p = landmarks()
    for tip in (12, 16, 20): p[tip, 1] = .7
    assert activate(engine, p).state == 'draw'
    # An already-confirmed pinch may flex slightly without losing the stroke.
    p[8, 1] = p[4, 1] = .49
    assert engine.update([hand(p)], .1, FogConfig())[0].state == 'draw'
