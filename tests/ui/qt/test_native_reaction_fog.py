"""Both camera modes share the native switch but use distinct worker protocols."""

from dataclasses import replace
import json

import pytest

pytest.importorskip("PySide6")


def test_native_reaction_and_fog_worker_commands(qt_app, tmp_path, monkeypatch):
    from mirra.modes.reaction.mode import MODE as reaction
    from mirra.modes.fog_mirror.mode import MODE as fog
    from mirra.ui.qt import bridge

    monkeypatch.setattr(bridge, "get_app_dir", lambda: str(tmp_path))
    modes = tuple(replace(m, native_worker=lambda: "test-core.exe") for m in (reaction, fog))
    ui = bridge.QtController(mode_specs=modes, initial_mode="reaction")
    assert ui.useNative
    ui.setUseNative(False)
    original = ui.worker_command("calibrate")
    ui.setUseNative(True)
    cmd = ui.worker_command("calibrate")
    assert cmd[:4] == ["test-core.exe", "--mode", "reaction", "--worker"]
    assert "--calibrate" in cmd and "--vcam" not in cmd
    assert cmd[cmd.index("--app-dir") + 1] == str(tmp_path)
    ui.setUseNative(False)
    assert ui.worker_command("calibrate") == original
    ui.selectMode("fog_mirror")
    ui.setUseNative(True)
    assert ui.worker_command("vcam")[2] == "fog_mirror"
    assert "--vcam" in ui.worker_command("vcam")
    assert "--vcam" not in ui.worker_command("preview")
    with pytest.raises(ValueError):
        ui.worker_command("calibrate")
    ui.consume_output(b'@@EVENT:{"type":"worker_ready","session":"new"}\n')
    cfg = json.loads(ui.controls.session.configuration_line())
    assert cfg["session"] == "new"
    assert cfg["patch"]["fog_delay_ms"] == 300


def test_native_detectors_are_mode_specific(tmp_path, monkeypatch):
    from mirra.core import paths
    from mirra.modes.fog_mirror.mode import native_worker as fog
    from mirra.modes.reaction.mode import native_worker as reaction

    monkeypatch.setattr(paths, "get_app_dir", lambda: str(tmp_path))
    root = tmp_path / "MirraCore"
    (root / "models").mkdir(parents=True)
    for filename in ("mirra-core.exe", "libmediapipe.dll", "models/hand_landmarker.task"):
        (root / filename).touch()
    assert fog() and reaction() is None
    for name in ("face_landmarker.task", "pose_landmarker_lite.task"):
        (root / "models" / name).touch()
    assert reaction() == fog()
