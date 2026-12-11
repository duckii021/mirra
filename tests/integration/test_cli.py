"""Run the public launcher outside the source working directory."""

import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]


def test_cli_help_from_another_directory(tmp_path):
    result = subprocess.run([sys.executable, str(ROOT / "app.py"), "--help"],
                            cwd=tmp_path, capture_output=True, text=True, timeout=30)
    assert result.returncode == 0, result.stderr
    assert "--calibrate" in result.stdout and "--worker" in result.stdout


def test_worker_events_from_another_directory(tmp_path):
    result = subprocess.run(
        [sys.executable, str(ROOT / "app.py"), "--mode", "reaction", "--worker",
         "--no-vcam", "--camera", "999", "--skip-check"],
        cwd=tmp_path, input="stop\n", capture_output=True, text=True,
        encoding="utf-8", errors="replace", timeout=45,
    )
    events = [json.loads(line.removeprefix("@@EVENT:")) for line in result.stdout.splitlines()
              if line.startswith("@@EVENT:")]
    assert [event["type"] for event in events] == ["loading_models", "opening_camera", "error"]
    assert events[1]["camera"] == 999
    assert result.returncode != 0
