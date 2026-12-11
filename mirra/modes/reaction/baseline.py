"""Calibration data and metadata; safe to import without camera libraries."""

import json
import os
from mirra.core.paths import get_app_dir
from .settings import CALIB_FILE, CALIB_VERSION, GENERIC_MEAN, GENERIC_SIGMA, SIGMA_CEIL


def load_calibration_info(app_dir: str | None = None) -> dict:
    """Return calibration metadata dict for UI status display without altering file."""
    base_dir = app_dir or get_app_dir()
    path = os.path.join(base_dir, CALIB_FILE)
    base = Baseline.load(path)
    return {
        "calibrated": not base.generic,
        "made": base.made,
        "samples": base.samples,
        "path": path,
    }


class Baseline:
    """Your resting face: a mean and a wobble for every channel."""

    def __init__(self, mean=None, sigma=None, samples=0, made=None):
        self.mean = mean or {}
        self.sigma = sigma or {}
        self.samples = samples
        self.made = made
        self.generic = not self.mean

    def z(self, name, value):
        """How far above your neutral this channel is, in standard deviations."""
        if self.generic:
            return (value - GENERIC_MEAN.get(name, 0.02)) / GENERIC_SIGMA
        m = self.mean.get(name)
        if m is None:
            return (value - GENERIC_MEAN.get(name, 0.02)) / GENERIC_SIGMA
        return (value - m) / self.sigma.get(name, SIGMA_CEIL)

    @property
    def neutral_turn(self):
        return self.mean.get("turn_signed", 0.0) if not self.generic else 0.0

    def save(self, path):
        with open(path, "w", encoding="utf-8") as fh:
            json.dump(
                {
                    "version": CALIB_VERSION,
                    "made": self.made,
                    "samples": self.samples,
                    "mean": self.mean,
                    "sigma": self.sigma,
                },
                fh,
                indent=1,
                sort_keys=True,
            )

    @staticmethod
    def load(path):
        try:
            with open(path, encoding="utf-8") as fh:
                data = json.load(fh)
        except (OSError, ValueError):
            return Baseline()
        if data.get("version") != CALIB_VERSION or not data.get("mean"):
            return Baseline()
        return Baseline(data["mean"], data.get("sigma", {}), data.get("samples", 0), data.get("made"))
