"""Bounded-resolution density mask; blur and final composition live on the GPU."""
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

    def configure(self, config: FogConfig) -> None:
        self.config = config

    def clear(self) -> None:
        self.plane.fill(0)
        self.paths.clear()
        self.wipes.clear()

    def refill(self) -> None:
        self.plane.fill(.55)
        self.paths.clear()
        self.wipes.clear()

    def _stamp(self, x, y, radius, strength, erase=False):
        radius = max(1., radius)
        x0, y0 = max(0, int(x - radius)), max(0, int(y - radius))
        x1, y1 = min(self.width, int(x + radius + 1)), min(self.height, int(y + radius + 1))
        if x0 >= x1 or y0 >= y1: return
        yy, xx = np.ogrid[y0:y1, x0:x1]
        distance = ((xx - x) ** 2 + (yy - y) ** 2) / (radius * radius)
        alpha = np.exp(-distance * 3.5).astype(np.float32) * strength
        alpha[distance > 1] = 0
        roi = self.plane[y0:y1, x0:x1]
        if erase:
            roi *= 1 - alpha
        else:
            roi += (1 - roi) * alpha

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
        active = {sample.id for sample in samples if sample.state in ('draw', 'wipe')}
        self.paths = {key: value for key, value in self.paths.items() if key in active}
        self.wipes = {key: value for key, value in self.wipes.items() if key in active}
        for sample in samples:
            x, y = sample.position[0] * self.width, sample.position[1] * self.height
            if sample.state == 'draw':
                self.wipes.pop(sample.id, None)
                radius = max(1, round(self.config.brush_radius * self.height / 720))
                previous = self.paths.get(sample.id) if sample.continuous else None
                if previous:
                    last, midpoint = previous
                    end = ((last[0] + x) / 2, (last[1] + y) / 2)
                    points = []
                    for t in np.linspace(0, 1, 7):
                        p = (1 - t) ** 2 * np.array(midpoint) + 2 * (1 - t) * t * np.array(last) + t * t * np.array(end)
                        points.append(p)
                    cv2.polylines(self.plane, [np.asarray(points, np.int32)], False, 0, radius * 2)
                else:
                    end = (x, y)
                    cv2.circle(self.plane, (round(x), round(y)), radius, 0, -1)
                self.paths[sample.id] = ((x, y), end)
            elif sample.state == 'wipe':
                self.paths.pop(sample.id, None)
                radius = max(2., sample.span * self.height * self.config.wipe_size)
                old = self.wipes.get(sample.id) if sample.continuous else None
                if old:
                    ox, oy, carry = old
                    distance = float(np.hypot(x - ox, y - oy))
                    step = radius * .5
                    if distance > self.width * .3:
                        self.wipes[sample.id] = (x, y, 0.)
                        continue
                    if distance < self.height / 720 * 1.5:
                        continue  # Retain the anchor so slow movement can accumulate.
                    if distance >= self.height / 720 * 1.5:
                        count = min(40, int((distance + carry) / step))
                        for index in range(1, count + 1):
                            fraction = min(1., (step * index - carry) / distance)
                            self._stamp(ox + (x - ox) * fraction, oy + (y - oy) * fraction, radius,
                                        self.config.wipe_strength, True)
                        carry = (distance + carry) - count * step
                    self.wipes[sample.id] = (x, y, carry)
                else:
                    self.wipes[sample.id] = (x, y, 0.)
