import json
import math

import pytest

from mirra.modes.fog_mirror.config import ConfigStore, FogConfig, validate_patch


def test_config_round_trip_and_defaults(tmp_path):
    store = ConfigStore(tmp_path / 'fog.json')
    default = store.load()
    assert default.density == .55 and default.brush_radius == 15
    changed = validate_patch(default, {'density': .8, 'mic_device': 'microphone-1'})
    store.save(changed)
    assert ConfigStore(store.path).load() == changed


@pytest.mark.parametrize('patch', [{'density': math.nan}, {'blur': True}, {'auto_fog': 1},
    {'density': -1}, {'unknown': 1}, {'brush_radius': 0}, {'mic_device': 12}])
def test_invalid_patch_is_atomic(patch):
    original = FogConfig()
    with pytest.raises(ValueError):
        validate_patch(original, patch)
    assert original == FogConfig()


def test_unknown_schema_is_not_overwritten(tmp_path):
    path = tmp_path / 'fog.json'
    raw = json.dumps({'version': 99, 'config': {'density': .8}})
    path.write_text(raw, encoding='utf-8')
    store = ConfigStore(path)
    assert store.load() == FogConfig()
    assert store.error
    with pytest.raises(OSError):
        store.save(FogConfig())
    assert path.read_text(encoding='utf-8') == raw


def test_corrupt_config_loads_defaults_and_reports_error(tmp_path):
    path = tmp_path / 'fog.json'
    path.write_text('{bad', encoding='utf-8')
    store = ConfigStore(path)
    assert store.load() == FogConfig()
    assert store.error


def test_unwritable_store_preserves_memory_state(tmp_path):
    parent_file = tmp_path / 'file'
    parent_file.write_text('occupied', encoding='utf-8')
    store = ConfigStore(parent_file / 'config.json')
    changed = validate_patch(FogConfig(), {'density': .9})
    with pytest.raises(OSError):
        store.save(changed)
    assert changed.density == .9


def test_only_explicit_reset_can_replace_unknown_schema(tmp_path):
    path = tmp_path / 'config.json'
    path.write_text('{"version":99}')
    store = ConfigStore(path)
    store.load()
    store.allow_reset()
    store.save(FogConfig())
    assert json.loads(path.read_text())['version'] == 1


def test_old_gesture_settings_keep_preferences_without_write_delay(tmp_path):
    store = ConfigStore(tmp_path / 'fog.json')
    store.path.write_text(json.dumps({'version': 1, 'config': {
        'draw_delay_ms': 200, 'wipe_guard_ms': 450, 'density': .8}}))
    config = store.load()
    assert config.density == .8 and config.fog_guard_ms == 450
    assert 'draw_delay_ms' not in config.to_dict()
