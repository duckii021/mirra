"""Worker entry commands retain paths and flags when packaging changes."""

from pathlib import Path
import sys

from mirra.ui.worker import build_worker_cmd


def test_source_worker_uses_absolute_launcher(monkeypatch, tmp_path):
    monkeypatch.chdir(tmp_path)
    cmd = build_worker_cmd("reaction", "preview", 2, "640x480", False)
    assert Path(cmd[1]) == Path(__file__).resolve().parents[2] / "app.py"
    assert "--no-vcam" in cmd and "--no-flip" in cmd


def test_frozen_worker_uses_executable(monkeypatch, tmp_path):
    executable = str(tmp_path / "Mirra.exe")
    monkeypatch.setattr(sys, "frozen", True, raising=False)
    monkeypatch.setattr(sys, "executable", executable)
    cmd = build_worker_cmd("custom", "calibrate", 1, "640x480", True)
    assert cmd[0] == executable and "app.py" not in cmd
    assert cmd[cmd.index("--mode") + 1] == "custom"
    assert "--calibrate" in cmd and "--no-flip" not in cmd
