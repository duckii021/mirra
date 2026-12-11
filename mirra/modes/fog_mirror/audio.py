"""Microphone RMS and mouth/audio gating. Raw audio is never retained or recorded."""
from dataclasses import dataclass
import math
import threading
import time

import numpy as np

from .config import FogConfig
from .tracking import MouthSample


@dataclass(frozen=True)
class AudioSample:
    level: float
    floor: float
    timestamp_s: float
    ready: bool
    error: str


def devices() -> list[dict]:
    import sounddevice as sd
    result = []
    for index, item in enumerate(sd.query_devices()):
        if item['max_input_channels'] > 0:
            host = sd.query_hostapis(item['hostapi'])['name']
            result.append({'id': host + '|' + item['name'], 'name': item['name'] + ' · ' + host, 'index': index})
    return result


class AudioMeter:
    def __init__(self):
        self._stream = None
        self._lock = threading.Lock()
        self._sample = AudioSample(0, .004, 0, False, '')
        self._warm_until = 0.
        self._floor = .004
        self._notice = ''

    def start(self, device_id: str | None) -> None:
        import sounddevice as sd
        self.close()
        requested = next((d for d in devices() if d['id'] == device_id), None)
        fallback = bool(device_id and requested is None)
        self._notice = 'Micro đã lưu không còn; đang dùng micro mặc định.' if fallback else ''
        self.remeasure()
        try:
            self._stream = sd.InputStream(device=requested['index'] if requested else None,
                channels=1, dtype='float32', samplerate=None, blocksize=1024, callback=self._callback)
            self._stream.start()
            if fallback:
                with self._lock:
                    self._sample = AudioSample(0, self._floor, time.monotonic(), False, 'Micro đã lưu không còn; đang dùng micro mặc định.')
        except Exception as error:
            if self._stream is not None:
                self._stream.close()
                self._stream = None
            with self._lock:
                self._sample = AudioSample(0, self._floor, time.monotonic(), False, str(error))

    def _callback(self, data, frames, timing, status):
        now = time.monotonic()
        level = float(np.sqrt(np.mean(data.astype(np.float64) ** 2)))
        if not math.isfinite(level): level = 0
        coefficient = .05 if level < self._floor else .0008
        self._floor += (level - self._floor) * coefficient
        with self._lock:
            self._sample = AudioSample(level, self._floor, now, now >= self._warm_until, str(status) if status else self._notice)

    def latest(self) -> AudioSample:
        with self._lock:
            sample = self._sample
        if self._stream is not None and (not self._stream.active or time.monotonic() - sample.timestamp_s > 1.5):
            return AudioSample(0, sample.floor, sample.timestamp_s, False, 'Micro đã ngắt kết nối hoặc ngừng trả âm thanh.')
        return sample

    def remeasure(self) -> None:
        self._floor = .004
        self._warm_until = time.monotonic() + 1.
        with self._lock:
            self._sample = AudioSample(0, self._floor, time.monotonic(), False, self._notice)

    def close(self) -> None:
        if self._stream is not None:
            try:
                self._stream.stop()
            finally:
                self._stream.close()
                self._stream = None


class FogGate:
    def __init__(self):
        self._active_since = None

    def update(self, audio: AudioSample, mouth: MouthSample | None, drawing: bool,
               now_s: float, config: FogConfig) -> float:
        # Audio argument is retained for protocol compatibility; no microphone is needed.
        eligible = (config.auto_fog and not drawing and mouth is not None
                    and 0 <= now_s - mouth.timestamp_s <= .35
                    and math.isfinite(mouth.openness) and math.isfinite(mouth.pucker_score)
                    and (mouth.openness >= config.mouth_threshold or mouth.pucker_score >= config.pucker_threshold))
        if not eligible:
            self._active_since = None
            return 0.
        if self._active_since is None:
            self._active_since = now_s
        strength = max(mouth.openness / max(config.mouth_threshold * 3, .01), mouth.pucker_score)
        return min(1., max(.25, strength)) if now_s - self._active_since >= .045 else 0.
