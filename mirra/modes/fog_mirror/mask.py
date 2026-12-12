"""Bounded-resolution density mask; blur and final composition live on the GPU."""
from collections import deque

import cv2
import numpy as np

from .config import FogConfig


class FogMask:
    def __init__(self, size: tuple[int, int], config: FogConfig, seed=None):
        width, height = size
        self.scale = min(1., 480 / height)
        self.width, self.height = max(1, round(width * self.scale)), max(1, round(height * self.scale))
        self.plane = np.zeros((self.height, self.width), np.float32)
        self.config = config
        self.random = np.random.default_rng(seed)
        self.paths = {}
        self.wipes = {}
        self._history = deque(maxlen=min(8, max(1, (16 << 20) // self.plane.nbytes)))
        self._stroke = 0
        self._paused = set()

    def configure(self, config: FogConfig) -> None:
        self.config = config

    def clear(self) -> None:
        self._reset(0.)

    def refill(self) -> None:
        self._reset(.55)

    def _reset(self, density: float) -> None:
        self.plane.fill(density)
        self.paths.clear()
        self.wipes.clear()
        self._history.clear()
        self._paused.clear()

    @property
    def can_undo(self) -> bool:
        return bool(self._history)

    def undo(self) -> bool:
        if not self._history:
            return False
        stroke, self.plane = self._history.pop()
        for key, (number, _) in list(self.paths.items()):
            if number == stroke:
                self._paused.add(key)
                del self.paths[key]
        return True

    def _planes(self):
        # Non-writing edits belong to every version of the fog, including undo.
        yield self.plane
        for _, plane in self._history:
            yield plane

    def _stamp(self, x, y, radius, strength, erase=False):
        radius = max(1., radius)
        x0, y0 = max(0, int(x - radius)), max(0, int(y - radius))
        x1, y1 = min(self.width, int(x + radius + 1)), min(self.height, int(y + radius + 1))
        if x0 >= x1 or y0 >= y1: return
        yy, xx = np.ogrid[y0:y1, x0:x1]
        distance = ((xx - x) ** 2 + (yy - y) ** 2) / (radius * radius)
        alpha = np.exp(-distance * 3.5).astype(np.float32) * strength
        alpha[distance > 1] = 0
        keep = 1 - alpha
        for plane in self._planes():
            roi = plane[y0:y1, x0:x1]
            roi *= keep
            if not erase:
                roi += alpha

    def add_fog(self, strength: float, center: tuple[float, float]) -> None:
        strength = min(1., max(0., strength))
        cx, cy = center[0] * self.width, (center[1] + .1) * self.height
        reach = min(self.width, self.height) * .43 * (.6 + strength * .7)
        for _ in range(12):
            angle = self.random.uniform(0, 2 * np.pi)
            distance = self.random.random() ** 1.3 * reach
            x = cx + np.cos(angle) * distance * 1.45
            y = cy + np.sin(angle) * distance - distance * .18
            radius = reach * self.random.uniform(.16, .42)
            alpha = .36 * (.3 + strength * .7) * self.random.uniform(.45, 1)
            self._stamp(x, y, radius, alpha)

    def apply_gestures(self, samples, dt_s: float) -> None:
        if self.config.auto_fog and sum(s.state == 'fog' for s in samples) == 1:
            # Integrate once per frame, independent of the camera frame rate.
            amount = min(.1, max(0., dt_s)) * .55
            for plane in self._planes():
                cv2.add(plane, amount, dst=plane)
                np.minimum(plane, 1., out=plane)
        active = {sample.id for sample in samples if sample.state in ('draw', 'wipe', 'gap')}
        self._paused.intersection_update(s.id for s in samples if s.state in ('draw', 'gap') and
                                         (s.continuous or s.state == 'gap'))
        self.paths = {key: value for key, value in self.paths.items() if key in active}
        self.wipes = {key: value for key, value in self.wipes.items() if key in active}
        for sample in samples:
            x, y = sample.position[0] * self.width, sample.position[1] * self.height
            if sample.state == 'draw':
                if sample.id in self._paused:
                    continue
                self.wipes.pop(sample.id, None)
                radius = max(1, round(self.config.brush_radius * self.height / 720))
                # The tracker already smooths the tip. End each segment at the cursor.
                end = round(x), round(y)
                if not sample.continuous or sample.id not in self.paths:
                    self._stroke += 1
                    self._history.append((self._stroke, self.plane.copy()))
                    self.paths[sample.id] = (self._stroke, end)
                stroke, previous = self.paths[sample.id]
                cv2.line(self.plane, previous, end, 0, radius * 2)
                # Another finger may have started a newer stroke concurrently.
                for number, plane in reversed(self._history):
                    if number <= stroke:
                        break
                    cv2.line(plane, previous, end, 0, radius * 2)
                self.paths[sample.id] = (stroke, end)
            elif sample.state == 'wipe':
                self.paths.pop(sample.id, None)
                radius = max(2., sample.span * self.height * self.config.wipe_size)
                old = self.wipes.get(sample.id) if sample.continuous else None
                if old:
                    ox, oy, carry = old
                    distance = float(np.hypot(x - ox, y - oy))
                    step = max(2., radius * .125)
                    if distance > self.width * .3:
                        self.wipes[sample.id] = (x, y, 0.)
                        continue
                    if distance < max(2., sample.span * self.height * .06):
                        continue  # Ignore jitter, keeping the anchor for slow sweeps.
                    count = min(40, int((distance + carry) / step))
                    strength = 1 - (1 - self.config.wipe_strength) ** (step / (radius * .5))
                    for index in range(1, count + 1):
                        fraction = min(1., (step * index - carry) / distance)
                        self._stamp(ox + (x - ox) * fraction, oy + (y - oy) * fraction,
                                    radius, strength, True)
                    self.wipes[sample.id] = (x, y, (distance + carry) % step)
                else:
                    self.wipes[sample.id] = (x, y, 0.)
