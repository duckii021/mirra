"""Shared timing helpers for Mirra."""
import time


class Clock:
    """Strictly increasing timestamps for the life of a detector, recalibrations included."""

    def __init__(self):
        self.t0, self.last = time.monotonic(), -1

    def next(self) -> int:
        self.last = max(int((time.monotonic() - self.t0) * 1000), self.last + 1)
        return self.last
