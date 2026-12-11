"""Time-based pinch/fist state machine independent of inference and rendering."""
from dataclasses import dataclass
import math
import numpy as np

from .config import FogConfig
from .tracking import TrackedHand


@dataclass(frozen=True)
class GestureSample:
    id: int
    state: str
    position: tuple[float, float]
    span: float
    continuous: bool


class GestureEngine:
    def __init__(self):
        self._states = {}

    def update(self, hands: list[TrackedHand], timestamp_s: float, config: FogConfig) -> list[GestureSample]:
        result, seen = [], set()
        for hand in hands:
            seen.add(hand.id)
            p = hand.landmarks[:, :2]
            norm = lambda a, b: float(np.linalg.norm(p[a] - p[b]))
            span = max(norm(0, 9), norm(5, 17), .01)
            palm = p[[0, 5, 9, 13, 17]].mean(axis=0)
            curled = sum(norm(tip, 0) < norm(pip, 0) for tip, pip in [(8, 6), (12, 10), (16, 14), (20, 18)])
            closed_thumb = np.linalg.norm(p[4] - palm) < .9 * span and norm(4, 5) < .9 * span
            fist = curled == 4 and closed_thumb
            old = self._states.get(hand.id)
            old_state = old['state'] if old else 'idle'
            pinch_on = .28 * (.8 + .4 * config.hand_sensitivity)
            pinch_off = max(.42, pinch_on + .12)
            pinch = norm(4, 8) / span < (pinch_off if old_state == 'draw' else pinch_on)
            extended_index = norm(8, 0) > 1.05 * norm(6, 0)
            writing_pose = curled < 3 or extended_index or (old_state == 'draw' and curled < 4)
            open_palm = (all(norm(tip, 0) > 1.15 * norm(pip, 0)
                             for tip, pip in [(8, 6), (12, 10), (16, 14), (20, 18)])
                         and norm(4, 5) > .55 * span and norm(4, 8) > .55 * span)
            raw = 'wipe' if fist else 'draw' if pinch and writing_pose else 'fog' if open_palm else 'idle'
            position = palm if raw in ('wipe', 'fog') else (p[4] + p[8]) / 2
            continuous = bool(old and old['state'] == raw and timestamp_s - old['time'] < .2
                              and np.linalg.norm(position - old['position']) < .2)
            if old is None:
                old = {'state': 'idle', 'candidate': raw, 'since': timestamp_s,
                       'position': position.copy(), 'time': timestamp_s}
            if old['candidate'] != raw:
                old['candidate'], old['since'] = raw, timestamp_s
            state = old['state']
            if timestamp_s - old['since'] >= (.12 if raw == 'fog' else .015):
                state = raw
            if state == 'fog' and raw != 'fog':
                state = 'idle'  # Stop fog immediately when the palm closes or pinches.
            if raw == 'fog' and state != 'fog':
                state = 'idle'  # Opening the hand ends writing/wiping during confirmation.
            if curled == 4 and state == 'draw':
                state = 'idle'  # Never draw while a fist waits for confirmation.
            if continuous:
                dt = max(0, timestamp_s - old['time'])
                alpha = 1 - config.smoothing ** (dt * 45)
                position = old['position'] + (position - old['position']) * alpha
            old.update(state=state, position=position.copy(), time=timestamp_s)
            self._states[hand.id] = old
            result.append(GestureSample(hand.id, state, tuple(map(float, position)), span, continuous and state == raw))
        for identifier in list(self._states):
            if identifier not in seen:
                old = self._states.pop(identifier)
                result.append(GestureSample(identifier, 'lost', tuple(old['position']), 0, False))
        return result


def fog_source(samples: list[GestureSample], config: FogConfig) -> tuple[float, float] | None:
    """Writing/wiping takes priority over another hand generating fog."""
    if not config.auto_fog or any(s.state in ('draw', 'wipe') for s in samples):
        return None
    return next((s.position for s in samples if s.state == 'fog'), None)
