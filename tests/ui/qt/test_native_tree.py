"""Christmas Tree and Snowman run exclusively on Mirra Rust Core."""

from dataclasses import replace

import pytest

pytest.importorskip("PySide6")


def test_tree_worker_selection(qt_app):
    from mirra.modes.christmas_tree.mode import MODE
    from mirra.modes.snowman.mode import MODE as snowman
    from mirra.ui.qt.bridge import QtController

    tree = replace(MODE, native_worker=lambda: "mirra-core.exe")
    snow = replace(snowman, native_worker=lambda: "snow/mirra-core.exe")
    missing = replace(MODE, id="missing_tree", native_worker=lambda: None)
    legacy = replace(tree, id="standard", native_worker=None, native_only=False)
    controller = QtController(mode_specs=(tree, snow, missing, legacy), initial_mode=tree.id)
    assert controller.nativeOnly and controller.nativeAvailable and controller.useNative
    # Native-only modes cannot be toggled back to Python.
    controller.setUseNative(False)
    assert controller.useNative
    controller.setCamera(1)
    controller.setVideoSize("640x480")
    controller.setMirror(False)
    expected = ["mirra-core.exe", "--mode", "christmas_tree", "--worker",
                "--camera", "1", "--size", "640x480", "--no-flip"]
    assert controller.worker_command("preview") == expected
    assert controller.worker_command("vcam") == expected + ["--vcam"]

    controller.selectMode("snowman")
    assert controller.nativeOnly and controller.nativeAvailable and controller.useNative
    assert controller.worker_command("preview")[:3] == ["snow/mirra-core.exe", "--mode", "snowman"]
    controller.setUseNative(False)
    assert controller.useNative

    controller.selectMode("missing_tree")
    assert controller.nativeOnly and not controller.nativeAvailable and not controller.useNative
    with pytest.raises(RuntimeError, match="MirraCore"):
        controller.worker_command("preview")
    errors = []
    controller.errorRaised.connect(errors.append)
    controller.requestAction("preview")
    assert errors and "MirraCore" in errors[-1] and not controller.running

    controller.selectMode("standard")
    assert not controller.nativeOnly and not controller.nativeAvailable and not controller.useNative
    assert controller.worker_command("vcam")[0] != expected[0]


def test_incomplete_installation_falls_back(tmp_path, monkeypatch):
    from mirra.core import paths
    from mirra.modes.christmas_tree.mode import native_worker
    from mirra.modes.snowman.mode import native_worker as snow_worker

    monkeypatch.setattr(paths, "get_app_dir", lambda: str(tmp_path))
    folder = tmp_path / "MirraCore"
    (folder / "models").mkdir(parents=True)
    for name in ("mirra-core.exe", "libmediapipe.dll", "models/hand_landmarker.task",
                 "models/pose_landmarker_lite.task"):
        (folder / name).touch()
    assert native_worker() is None
    (folder / "models/selfie_segmenter_landscape.tflite").touch()
    assert native_worker() == str(folder / "mirra-core.exe")
    assert snow_worker() is None
    (folder / "models/face_landmarker.task").touch()
    assert snow_worker() == str(folder / "mirra-core.exe")


def test_lock_toolbar_button_visibility_and_two_way_sync(qt_app, monkeypatch):
    import json
    from PySide6.QtCore import QMetaObject, QObject
    from mirra.modes import MODE_REGISTRY
    from mirra.ui.qt.app import create_engine
    from mirra.ui.qt.bridge import QtController

    specs = tuple(
        replace(m, native_worker=(lambda m=m: "mirra-core.exe") if m.supports_lock else m.native_worker)
        for m in MODE_REGISTRY
    )
    controller = QtController(mode_specs=specs, initial_mode="reaction")
    sent = []
    monkeypatch.setattr(controller, "sendCommand", sent.append)
    engine = create_engine(controller)
    root = engine.rootObjects()[0]
    try:
        qt_app.processEvents()
        button = root.findChild(QObject, "lockButton")
        toggle = root.findChild(QObject, "nativeEngine")
        missing_banner = root.findChild(QObject, "nativeMissingBanner")
        assert button is not None and toggle is not None and missing_banner is not None
        assert not controller.supportsLock and not button.property("visible")

        controller.selectMode("fog_mirror")
        qt_app.processEvents()
        assert not controller.supportsLock and not button.property("visible")

        controller.selectMode("christmas_tree")
        qt_app.processEvents()
        assert controller.supportsLock and button.property("visible")
        assert not toggle.property("visible")
        assert not missing_banner.property("visible")
        assert not button.property("enabled")

        # Streaming on Rust Core enables Khóa (L) and dispatches "lock".
        running = True
        controller._action = "preview"
        monkeypatch.setattr(type(controller), "running", property(lambda self: running))
        controller.stateChanged.emit()
        qt_app.processEvents()
        assert button.property("enabled")
        assert button.property("text") == "Khóa (L)"
        assert QMetaObject.invokeMethod(button, "clicked")
        qt_app.processEvents()
        assert sent == ["lock"]

        # Rust event updates Qt button state and color immediately.
        controller.consume_output(('@@EVENT:' + json.dumps({"type": "lock_changed", "locked": True}) + '\n').encode())
        qt_app.processEvents()
        assert controller.locked and button.property("text") == "Mở khóa (L)"
        assert str(button.property("tone").name()).lower() == "#d97706"

        controller.consume_output(('@@EVENT:' + json.dumps({"type": "lock_changed", "locked": False}) + '\n').encode())
        qt_app.processEvents()
        assert not controller.locked and button.property("text") == "Khóa (L)"
        assert str(button.property("tone").name()).lower() == "#1e293b"

        # Shortcut (T) button toggles lights on Tree, disables while locked, and one-shots melt on Snowman.
        shortcut = root.findChild(QObject, "shortcutButton")
        assert shortcut is not None and shortcut.property("visible") and shortcut.property("enabled")
        assert shortcut.property("text") == "Bật đèn (T)"
        assert QMetaObject.invokeMethod(shortcut, "clicked")
        qt_app.processEvents()
        assert sent[-1] == "shortcut"

        controller.consume_output(('@@EVENT:' + json.dumps({"type": "shortcut_state", "active": True}) + '\n').encode())
        qt_app.processEvents()
        assert controller.shortcutActive and shortcut.property("text") == "Tắt đèn (T)"
        assert shortcut.property("enabled")

        controller.consume_output(('@@EVENT:' + json.dumps({"type": "lock_changed", "locked": True}) + '\n').encode())
        qt_app.processEvents()
        assert not shortcut.property("enabled")

        # Switching to snowman preserves supportsLock/supportsShortcut and disables Làm tan (T) while melting.
        running = False
        controller._finished(0, 0)
        controller.selectMode("snowman")
        running = True
        controller._action = "preview"
        controller.stateChanged.emit()
        qt_app.processEvents()
        assert controller.supportsLock and not controller.locked and not toggle.property("visible")
        assert shortcut.property("text") == "Làm tan (T)" and shortcut.property("enabled")
        controller.consume_output(('@@EVENT:' + json.dumps({"type": "shortcut_state", "active": True}) + '\n').encode())
        qt_app.processEvents()
        assert shortcut.property("text") == "Đang tan…" and not shortcut.property("enabled")
    finally:
        root.close()
        controller.shutdown()
        engine.deleteLater()
        qt_app.processEvents()


def test_native_cli_reports_missing_core_cleanly(tmp_path, monkeypatch):
    from mirra.core import paths
    from mirra.modes.christmas_tree.mode import run_cli

    monkeypatch.setattr(paths, "get_app_dir", lambda: str(tmp_path))
    with pytest.raises(SystemExit) as exc:
        run_cli(["--no-vcam"])
    assert "MirraCore" in str(exc.value)
