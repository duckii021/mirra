"""Checks for package boundaries and the mode extension contract."""

from pathlib import Path
import subprocess
import sys


def test_development_resource_root():
    from mirra.core.paths import get_app_dir, get_bundle_dir, resolve_mode_assets_dir

    root = Path(__file__).resolve().parents[1]
    assert Path(get_app_dir()) == root
    assert Path(get_bundle_dir()) == root
    assert Path(resolve_mode_assets_dir("reaction")) == root / "assets" / "reaction"


def test_registry_does_not_import_gui_or_detectors():
    root = Path(__file__).resolve().parents[1]
    code = (
        "import sys; from mirra.modes import get_mode; "
        "mode = get_mode('reaction'); "
        "assert callable(mode.run_cli); assert callable(mode.create_view); "
        "assert not any(m in sys.modules for m in ('tkinter', 'customtkinter', 'mediapipe', 'cv2'))"
    )
    result = subprocess.run([sys.executable, "-c", code], cwd=root, capture_output=True, text=True, timeout=30)
    assert result.returncode == 0, result.stderr
