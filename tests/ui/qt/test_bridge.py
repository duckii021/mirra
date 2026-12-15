"""Qt controller integration with mode metadata and camera workers."""

import json
from pathlib import Path
import sys
import time

import pytest

pytest.importorskip("PySide6")


def spin_until(app, predicate, timeout=5):
    deadline = time.monotonic() + timeout
    while not predicate() and time.monotonic() < deadline:
        app.processEvents()
        time.sleep(.005)
    return predicate()


def test_generic_mode_and_calibration_prompts_are_independent(qt_app, monkeypatch):
    from mirra.modes import ModeSpec
    from mirra.ui.qt.bridge import QtController
    modes = tuple(ModeSpec(name, name, "Generic mode", True, name + ".json", None, lambda args: None)
                  for name in ("first", "second"))
    controller = QtController(mode_specs=modes, initial_mode="second")
    assert controller.modeId == "second"
    assert controller.poses == []
    assert {action["actionId"] for action in controller.actions} == {"calibrate", "preview", "vcam"}
    prompts, launches = [], []
    controller.calibrationRequested.connect(prompts.append)
    monkeypatch.setattr(controller, "startAction", lambda action: launches.append((controller.modeId, action)))
    controller.requestAction("preview")
    assert prompts == ["preview"] and launches == []
    controller.skipCalibration("preview")
    controller.requestAction("preview")
    assert launches == [("second", "preview"), ("second", "preview")]
    controller.selectMode("first")
    controller.requestAction("preview")
    assert prompts == ["preview", "preview"]


def test_camera_probe_preserves_selected_device_id(qt_app, monkeypatch):
    from mirra.ui.qt import bridge
    controller = bridge.QtController()
    controller.setCamera(2)
    monkeypatch.setattr(bridge, "probe_cameras", lambda: [(0, 1280, 720), (2, 640, 480)], raising=False)
    controller.probeCameras()
    assert spin_until(qt_app, lambda: not controller.probeBusy)
    assert [option["cameraIndex"] for option in controller.cameras] == [0, 2]
    assert controller.cameraSelectionIndex == 1
    command = controller.worker_command("preview")
    assert command[command.index("--camera") + 1] == "2"


def test_camera_change_does_not_display_a_different_size_than_requested(qt_app):
    from mirra.ui.qt.bridge import QtController
    controller = QtController()
    controller.setVideoSize('1920x1080')
    controller.setCamera(1)
    assert controller.videoSize in controller.videoSizes


def test_stop_terminates_an_unresponsive_worker(qt_app):
    from mirra.ui.qt.bridge import QtController
    controller = QtController()
    python = Path(sys.executable).with_name("pythonw.exe")
    controller.process.start(str(python if python.exists() else sys.executable), ["-c", "import time; time.sleep(60)"])
    assert controller.process.waitForStarted(3000)
    try:
        controller.stop()
        assert spin_until(qt_app, lambda: not controller.running, timeout=6)
    finally:
        controller.shutdown()


def test_refresh_reloads_changed_asset_urls(qt_app, monkeypatch, tmp_path):
    import os
    from mirra.modes.reaction import qt
    from mirra.ui.qt.bridge import QtController
    monkeypatch.setattr(qt, "resolve_mode_assets_dir", lambda mode: str(tmp_path))
    asset = tmp_path / "heart.png"
    asset.write_bytes(b"placeholder")
    controller = QtController()
    before = next(pose["imageUrl"] for pose in controller.poses if pose["poseId"] == "heart")
    modified = asset.stat().st_mtime_ns + 1_000_000_000
    os.utime(asset, ns=(modified, modified))
    controller.reloadAssets()
    after = next(pose["imageUrl"] for pose in controller.poses if pose["poseId"] == "heart")
    assert before != after


def test_qt_content_and_settings_use_existing_modes(qt_app):
    from mirra import __version__
    from mirra.ui.qt.bridge import QtController
    controller = QtController()
    assert controller.modeId == "reaction"
    assert len(controller.poses) == 14
    assert controller.version == __version__
    controller.setCamera(2)
    controller.setVideoSize("640x480")
    controller.setMirror(False)
    command = controller.worker_command("preview")
    assert command[command.index("--camera") + 1] == "2"
    assert command[command.index("--size") + 1] == "640x480"
    assert "--no-flip" in command and "--vcam" not in command
    if controller.nativeAvailable:
        controller.setUseNative(False)
        assert "--no-vcam" in controller.worker_command("preview")
        controller.setUseNative(True)
    with pytest.raises(ValueError):
        controller.worker_command("unknown")


def test_worker_events_decode_split_utf8_and_invalid_json(qt_app):
    from mirra.ui.qt.bridge import QtController
    controller = QtController()
    data = ('dòng chữ\n@@EVENT:' + json.dumps({"type": "running_preview"}) + '\n@@EVENT:bad\n').encode()
    for byte in data:
        controller.consume_output(bytes([byte]))
    assert "dòng chữ" in controller.logs
    assert "Preview" in controller.status
    assert "@@EVENT:bad" in controller.logs


def test_qt_worker_startup_error_restores_idle_state(qt_app):
    from mirra.ui.qt.bridge import QtController
    controller = QtController()
    controller.setCamera(9999)
    controller.startAction("preview")
    deadline = time.monotonic() + 20
    while controller.running and time.monotonic() < deadline:
        qt_app.processEvents()
        time.sleep(.01)
    try:
        assert not controller.running
        assert "9999" in controller.logs
        assert "camera" in controller.logs.lower()
    finally:
        controller.shutdown()
