"""Classify both hands before deciding whether an open palm should wipe."""
from dataclasses import dataclass

import numpy as np

from .config import FogConfig
from .tracking import TrackedHand

STROKE_GAP_S = .10
DRAW_HOLD_MS = 100


@dataclass(frozen=True)
class GestureSample:
    id: int
    state: str
    position: tuple[float, float]
    span: float
    continuous: bool
    progress: float = 0.


@dataclass
class _Candidate:
    action: str
    since: float
    last: float
    position: np.ndarray
    active: bool = False
    missing: bool = False


def _skeleton_pointer(joints: np.ndarray, sensitivity: float, writing: bool) -> bool:
    # Compare each finger's base-to-tip reach to the length along its bones.
    # Both distances remain meaningful when the camera sees the finger end-on.
    fingers = joints[5:21].reshape(4, 4, 3)
    lengths = np.linalg.norm(np.diff(fingers, axis=1), axis=2).sum(axis=1)
    reaches = fingers[:, 3] - fingers[:, 0]
    straight = np.linalg.norm(reaches, axis=1) / np.maximum(lengths, 1e-6)
    threshold = .96 - .08 * sensitivity - (.07 if writing else 0.)
    if straight[0] < threshold or np.any(straight[1:] > .9):
        return False
    # A closed fist can also have tips nearer the lens than the wrist.
    # Require the index to project beyond the folded fingers.
    return (-reaches[0, 2] > .4 * lengths[0]
            and joints[8, 2] + .1 * lengths[0] < np.median(joints[[12, 16, 20], 2]))


def _pose(hand: TrackedHand, sensitivity: float, writing: bool):
    p = hand.landmarks[:, :2]
    palm = p[[0, 5, 9, 13, 17]].mean(axis=0)
    distances = np.linalg.norm(p - p[0], axis=1)
    span = max(float(distances[9]), float(np.linalg.norm(p[5] - p[17])), .01)
    tips = distances[[8, 12, 16, 20]]
    joints = distances[[6, 10, 14, 18]]
    extended = tips > joints * (1.2 - .1 * sensitivity)
    if extended.all() and min(np.linalg.norm(p[4] - p[i]) for i in (5, 8)) > .55 * span:
        return 'palm', palm, span
    # Allow one loosely folded finger, but reject an extended second finger.
    pointing = tips[0] > joints[0] * (1.15 - .1 * sensitivity - (.055 if writing else 0.))
    folded = tips[1:] < joints[1:] * (1 + .08 * sensitivity)
    if pointing and folded.sum() >= 2 and not extended[1:].any():
        return 'draw', p[8], span
    skeleton = hand.world if hand.world is not None else hand.landmarks
    if skeleton.shape == (21, 3) and _skeleton_pointer(skeleton, sensitivity, writing):
        return 'draw', p[8], span
    return 'idle', palm, span


class GestureEngine:
    def __init__(self):
        self._states: dict[int, _Candidate] = {}
        self._pair = set()
        self._pair_ended = float('-inf')

    def update(self, hands: list[TrackedHand], timestamp_s: float, config: FogConfig) -> list[GestureSample]:
        poses = {}
        for hand in hands:
            old = self._states.get(hand.id)
            drawing = bool(old and old.active and old.action == 'draw'
                           and timestamp_s - old.last <= (STROKE_GAP_S if old.missing else .25))
            poses[hand.id] = _pose(hand, config.hand_sensitivity, drawing)
        palms = {key for key, (pose, _, _) in poses.items() if pose == 'palm'}
        writing = config.draw_enabled and any(pose == 'draw' for pose, _, _ in poses.values())
        pair = palms if len(palms) == 2 else set()
        if self._pair and not pair:
            self._pair_ended = timestamp_s
        pair_changed = pair != self._pair
        self._pair = pair
        result = []
        for key in self._states.keys() - poses.keys():
            last = self._states[key]
            if config.draw_enabled and last.active and last.action == 'draw' and timestamp_s - last.last <= STROKE_GAP_S:
                last.missing = True
                result.append(GestureSample(key, 'gap', tuple(last.position), 0, False))
            else:
                del self._states[key]
                result.append(GestureSample(key, 'lost', tuple(last.position), 0, False))

        for key, (pose, position, span) in poses.items():
            action, delay = 'idle', 0.
            if pose == 'palm' and pair:
                if config.wipe_enabled:
                    action, delay = 'wipe', config.wipe_delay_ms
            elif pose == 'palm' and config.auto_fog and not writing:
                action, delay = 'fog', config.fog_delay_ms
            elif pose == 'draw' and config.draw_enabled:
                action, delay = 'draw', DRAW_HOLD_MS

            old = self._states.get(key)
            if (old is None or old.action != action or timestamp_s - old.last > .25
                    or (old.missing and (timestamp_s - old.last > STROKE_GAP_S
                                         or np.linalg.norm(position - old.position) >= min(.08, span * .65)))
                    or (action == 'wipe' and pair_changed)):
                old = _Candidate(action, timestamp_s, timestamp_s, position)
            deadline = old.since + delay / 1000
            if action == 'fog':
                # A missing second hand may just be a momentary tracking dropout.
                deadline = max(deadline, self._pair_ended + config.fog_guard_ms / 1000)
            active = action != 'idle' and timestamp_s >= deadline
            continuous = active and old.active and np.linalg.norm(position - old.position) < .2
            if continuous:
                alpha = 1 - config.smoothing ** ((timestamp_s - old.last) * 45)
                position = old.position + (position - old.position) * alpha
            progress = 0.
            if action != 'idle' and not active:
                progress = (timestamp_s - old.since) / (deadline - old.since)
            self._states[key] = _Candidate(action, old.since, timestamp_s, position.copy(), active)
            result.append(GestureSample(key, action if active else 'idle', tuple(map(float, position)),
                                        span, bool(continuous), progress))
        return result
