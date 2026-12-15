"""Resolve a complete optional native worker without importing camera engines."""
from pathlib import Path

from mirra.core import paths


def find_worker(*models: str) -> str | None:
    root = Path(paths.get_app_dir())
    for folder in (root / "MirraCore", root / "dist-native" / "MirraCore"):
        exe = folder / "mirra-core.exe"
        if exe.is_file() and (folder / "libmediapipe.dll").is_file() and all(
            (folder / "models" / model).is_file() for model in models
        ):
            return str(exe)
    return None
