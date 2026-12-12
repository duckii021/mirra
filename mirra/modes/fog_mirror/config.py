"""Validated, versioned Fog Mirror settings without camera/UI imports."""
from dataclasses import asdict, dataclass, replace
import json
import math
import os
from pathlib import Path
import tempfile


@dataclass(frozen=True)
class FogConfig:
    density: float = .55
    blur: float = 18.
    whiteness: float = .62
    brush_radius: float = 15.
    wipe_size: float = 1.6
    wipe_strength: float = .34
    hand_sensitivity: float = .5
    smoothing: float = .45
    audio_sensitivity: float = .5
    mouth_threshold: float = .045
    pucker_threshold: float = .4
    auto_fog: bool = True
    draw_enabled: bool = True
    wipe_enabled: bool = True
    show_cursor: bool = True
    fog_delay_ms: float = 300
    wipe_delay_ms: float = 100
    fog_guard_ms: float = 300
    mic_device: str | None = None

    def to_dict(self) -> dict:
        return asdict(self)


RANGES = {'density': (0, 1), 'blur': (0, 60), 'whiteness': (0, 1),
          'brush_radius': (2, 80), 'wipe_size': (.3, 4), 'wipe_strength': (.01, 1),
          'fog_delay_ms': (100, 1000), 'wipe_delay_ms': (30, 500),
          'fog_guard_ms': (100, 1000),
          'hand_sensitivity': (0, 1), 'smoothing': (.1, .9),
          'audio_sensitivity': (0, 1), 'mouth_threshold': (.005, .4), 'pucker_threshold': (.1, .9)}


def validate_patch(current: FogConfig, patch: dict) -> FogConfig:
    if not isinstance(patch, dict):
        raise ValueError('Configuration must be an object')
    changes = {}
    for key, value in patch.items():
        if key in RANGES:
            lo, hi = RANGES[key]
            if type(value) not in (float, int) or not math.isfinite(value) or not lo <= value <= hi:
                raise ValueError(f'{key}: expected number in {lo}..{hi}')
            changes[key] = float(value)
        elif key in ('auto_fog', 'draw_enabled', 'wipe_enabled', 'show_cursor') and type(value) is bool:
            changes[key] = value
        elif key == 'mic_device' and (value is None or isinstance(value, str) and len(value) <= 500):
            changes[key] = value
        else:
            raise ValueError(f'Unknown or invalid setting: {key}')
    return replace(current, **changes)


class ConfigStore:
    def __init__(self, path: Path):
        self.path = Path(path)
        self.error = ''
        self._unsupported = False

    def load(self) -> FogConfig:
        self.error = ''
        try:
            data = json.loads(self.path.read_text(encoding='utf-8'))
            if not isinstance(data, dict) or data.get('version') != 1:
                self._unsupported = True
                raise ValueError('Unsupported configuration version; file preserved')
            values = data['config']
            if isinstance(values, dict):
                values.pop('draw_delay_ms', None)
                if 'wipe_guard_ms' in values:
                    values.setdefault('fog_guard_ms', values.pop('wipe_guard_ms'))
            return validate_patch(FogConfig(), values)
        except FileNotFoundError:
            return FogConfig()
        except (OSError, ValueError, KeyError, TypeError) as error:
            self.error = str(error)
            return FogConfig()

    def save(self, config: FogConfig) -> None:
        if self._unsupported:
            raise OSError('Unsupported configuration version; cannot overwrite this file')
        validated = validate_patch(FogConfig(), config.to_dict())
        temporary = None
        try:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            with tempfile.NamedTemporaryFile(mode='w', encoding='utf-8', dir=self.path.parent,
                                             prefix='.fog-', suffix='.tmp', delete=False) as stream:
                temporary = stream.name
                json.dump({'version': 1, 'config': validated.to_dict()}, stream, ensure_ascii=False, indent=2)
                stream.flush()
                os.fsync(stream.fileno())
            os.replace(temporary, self.path)
            self.error = ''
        except OSError as error:
            self.error = str(error)
            raise
        finally:
            if temporary and os.path.isfile(temporary):
                os.unlink(temporary)

    def allow_reset(self) -> None:
        """Only call after the user's explicit Reset settings action."""
        self._unsupported = False
