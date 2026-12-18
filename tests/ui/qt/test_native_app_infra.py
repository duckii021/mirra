"""Tests for Rust Core application infrastructure, inspection, and probing."""

import json
import sys
import pytest

from mirra.core.native_worker import (
    driver_status_native,
    find_core_exe,
    inspect_native,
    parse_native_cameras,
    probe_native_formats,
    save_fog_config_native,
)
from mirra.modes.reaction.catalog import POSE_CATALOG


def test_parse_native_cameras_and_probe_formats(monkeypatch):
    sample_stdout = "\n".join([
        "noise before event",
        "@@EVENT:" + json.dumps({
            "type": "camera",
            "index": 0,
            "name": "Integrated Webcam",
            "formats": [[640, 480, 30], [1920, 1080, 30], [1280, 720, 30], [1280, 720, 15], [800, 600, 30]],
            "error": None,
        }),
        "@@EVENT:" + json.dumps({
            "type": "camera",
            "index": 1,
            "name": "Unity Video Capture",
            "formats": None,
            "error": "No stream",
        }),
        "@@EVENT:" + json.dumps({"type": "other", "ok": True}),
    ])
    cams = parse_native_cameras(sample_stdout)
    assert [c["index"] for c in cams] == [0, 1]
    assert cams[0]["name"] == "Integrated Webcam"

    monkeypatch.setattr("mirra.core.native_worker.probe_native_cameras", lambda exe=None, timeout=10.0: cams)
    assert probe_native_formats(0) == ["1280x720", "1920x1080", "640x480", "800x600"]
    assert probe_native_formats(1) == []
    assert probe_native_formats(99) == []


def test_bridge_probe_prefers_native_and_falls_back_to_opencv(monkeypatch):
    pytest.importorskip("PySide6")
    from mirra.ui.qt import bridge

    sample_cams = [
        {"type": "camera", "index": 0, "name": "USB Cam", "formats": [[640, 480, 30], [1920, 1080, 30]], "error": None},
        {"type": "camera", "index": 2, "name": "Broken Cam", "formats": None, "error": "Failed"},
        {"type": "camera", "index": 3, "name": "HD Cam", "formats": [[1280, 720, 30], [1920, 1080, 30]], "error": None},
    ]
    monkeypatch.setattr(bridge, "probe_native_cameras", lambda: sample_cams)
    monkeypatch.setattr(bridge, "probe_native_formats", lambda idx: ["1280x720", "640x480"] if idx == 0 else [])

    # Native path must succeed without importing or calling mirra.core.camera.
    monkeypatch.setitem(sys.modules, "mirra.core.camera", None)
    assert bridge.probe_cameras() == [(0, 1920, 1080), (3, 1280, 720)]
    assert bridge.probe_camera_formats(0) == ["1280x720", "640x480"]

    # Fallback path when MirraCore returns empty.
    class FakeCameraModule:
        @staticmethod
        def CameraFormat(w, h):
            return (w, h)

        @staticmethod
        def probe_cameras():
            return [(5, 640, 480)]

        @staticmethod
        def probe_camera_formats(index, candidates):
            class Mode:
                def __init__(self, w, h):
                    self.width, self.height = w, h
            return [Mode(640, 480)] if index == 5 else []

    monkeypatch.setitem(sys.modules, "mirra.core.camera", FakeCameraModule)
    monkeypatch.setattr(bridge, "probe_native_cameras", lambda: [])
    assert bridge.probe_cameras() == [(5, 640, 480)]
    assert bridge.probe_camera_formats(5) == ["640x480"]


def test_inspect_native_parity_against_built_core(tmp_path):
    exe = find_core_exe()
    if not exe:
        pytest.skip("dist-native/MirraCore/mirra-core.exe not built")

    info = inspect_native(app_dir=str(tmp_path), exe=exe)
    assert info is not None and info["type"] == "inspect"
    assert [m["id"] for m in info["modes"]] == ["reaction", "fog_mirror", "christmas_tree", "snowman"]
    assert [(p["id"], p["key"], p["title"]) for p in info["poses"]] == [
        (p.id, p.key, p.title) for p in POSE_CATALOG
    ]
    assert info["calibration"]["calibrated"] is False
    assert info["fog_config"]["config"]["density"] == 0.55

    (tmp_path / "calibration_reaction.json").write_text(
        json.dumps({
            "version": 1,
            "samples": 40,
            "made": "2026-12-15 12:00",
            "mean": {"jawOpen": 0.04},
            "sigma": {"jawOpen": 0.02},
        }),
        encoding="utf-8",
    )
    updated = inspect_native(app_dir=str(tmp_path), exe=exe)
    assert updated is not None
    assert updated["calibration"]["calibrated"] is True
    assert updated["calibration"]["samples"] == 40


def test_driver_status_and_save_fog_config_native(tmp_path):
    exe = find_core_exe()
    if not exe:
        pytest.skip("dist-native/MirraCore/mirra-core.exe not built")

    status = driver_status_native(exe=exe)
    assert status is not None and status["type"] == "driver_status"
    assert isinstance(status["installed"], bool)

    saved = save_fog_config_native({"density": 0.78, "blur": 24.0}, app_dir=str(tmp_path), exe=exe)
    assert saved is not None
    assert saved["config"]["density"] == 0.78
    assert saved["config"]["blur"] == 24.0

    with pytest.raises(ValueError):
        save_fog_config_native({"density": 9.0}, app_dir=str(tmp_path), exe=exe)

    cfg_path = tmp_path / "fog_mirror_config.json"
    assert json.loads(cfg_path.read_text(encoding="utf-8"))["config"]["density"] == 0.78

    # Unknown schema is preserved unless reset=True.
    future = json.dumps({"version": 99, "config": {"future": True}})
    cfg_path.write_text(future, encoding="utf-8")
    with pytest.raises(ValueError, match="Unsupported"):
        save_fog_config_native({"density": 0.4}, app_dir=str(tmp_path), exe=exe)
    assert cfg_path.read_text(encoding="utf-8") == future

    reset = save_fog_config_native({"density": 0.4}, app_dir=str(tmp_path), reset=True, exe=exe)
    assert reset is not None and reset["config"]["density"] == 0.4
