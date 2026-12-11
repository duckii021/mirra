import sys
from mirra.core import paths as mirra_core


def test_frozen_path_resolution_prefers_app_dir(tmp_path, monkeypatch):
    app_dir = tmp_path / "app"
    bundle_dir = tmp_path / "app" / "_internal"
    (bundle_dir / "assets" / "reaction").mkdir(parents=True)
    (bundle_dir / "models").mkdir(parents=True)
    (app_dir / "assets" / "reaction").mkdir(parents=True)

    fake_exe = app_dir / "Mirra.exe"
    fake_exe.write_text("", encoding="utf-8")

    monkeypatch.setattr(sys, "frozen", True, raising=False)
    monkeypatch.setattr(sys, "executable", str(fake_exe))
    monkeypatch.setattr(sys, "_MEIPASS", str(bundle_dir), raising=False)

    assert mirra_core.get_app_dir() == str(app_dir)
    assert mirra_core.get_bundle_dir() == str(bundle_dir)
    assert mirra_core.resolve_mode_assets_dir("reaction") == str(app_dir / "assets" / "reaction")
    assert mirra_core.resolve_dir("models") == str(bundle_dir / "models")
