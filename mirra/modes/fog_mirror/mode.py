"""Lightweight registry entry; no UI, audio, detector or GPU imports here."""
from pathlib import Path
from mirra.modes.base import ModeSpec


def run_cli(argv: list[str] | None = None) -> None:
    from .engine import main
    main(argv)


def load_qt_content() -> dict:
    from .qt import content
    return content()


def load_config_spec(app_dir=None) -> dict:
    from mirra.core.paths import get_app_dir
    from .config import ConfigStore, FogConfig, validate_patch
    store = ConfigStore(Path(app_dir or get_app_dir()) / 'fog_mirror_config.json')
    config = store.load()
    return {'values': config.to_dict(), 'defaults': FogConfig().to_dict(), 'error': store.error,
            'validate': lambda values, patch: validate_patch(validate_patch(FogConfig(), values), patch).to_dict(),
            'save': lambda values: store.save(validate_patch(FogConfig(), values)), 'reset': store.allow_reset}


MODE = ModeSpec(id='fog_mirror', name='Fog Mirror',
    tagline='Mở bàn tay tạo sương · nắm tay để lau · chụm cái–trỏ để viết',
    supports_calibration=False, calibration_file=None, assets_subdir=None,
    run_cli=run_cli, load_qt_content=load_qt_content,
    load_qt_controls=lambda: str(Path(__file__).parent / 'qml/FogControls.qml'),
    load_config_spec=load_config_spec)
