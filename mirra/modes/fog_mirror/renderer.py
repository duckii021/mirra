"""Composed GPU frame shared by Preview, PNG and virtual camera."""
from dataclasses import dataclass
import numpy as np

from .config import FogConfig
from .gpu import GpuCompositor
from .mask import FogMask


@dataclass(frozen=True)
class RenderedFrame:
    image_bgr: np.ndarray
    timestamp_s: float


class FogRenderer:
    def __init__(self, size: tuple[int, int], config: FogConfig):
        self.config = config
        self.mask = FogMask(size, config)
        self.gpu = GpuCompositor(size, (self.mask.width, self.mask.height))
        self.size = size

    def configure(self, config: FogConfig) -> None:
        self.config = config
        self.mask.configure(config)

    def apply_gestures(self, samples, dt_s: float) -> None:
        self.mask.apply_gestures(samples, dt_s)

    def add_fog(self, strength: float, center: tuple[float, float]) -> None:
        self.mask.add_fog(strength, center)

    def clear(self) -> None:
        self.mask.clear()

    def undo(self) -> bool:
        return self.mask.undo()

    def refill(self) -> None:
        self.mask.refill()

    def render(self, frame_bgr: np.ndarray, timestamp_s: float) -> RenderedFrame:
        image = self.gpu.render(frame_bgr, self.mask.plane, self.config.density,
                                self.config.blur * self.size[1] / 720, self.config.whiteness)
        return RenderedFrame(image, timestamp_s)

    def close(self) -> None:
        self.gpu.close()
