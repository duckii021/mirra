"""Worker command construction and pipe parsing, independent of widgets."""

import json
import os
import subprocess
import sys
from mirra.core.paths import get_bundle_dir


def build_worker_cmd(
    mode_id: str, action: str, camera_idx: int, size_str: str, mirror: bool
) -> list[str]:
    if getattr(sys, "frozen", False):
        cmd = [sys.executable]
    else:
        app_entry = os.path.join(get_bundle_dir(), "app.py")
        cmd = [sys.executable, app_entry]

    cmd.extend(["--mode", mode_id, "--worker", "--camera", str(camera_idx), "--size", size_str, "--skip-check"])
    if not mirror:
        cmd.append("--no-flip")
    if action == "calibrate":
        cmd.append("--calibrate")
    elif action == "preview":
        cmd.append("--no-vcam")
    return cmd


def read_worker_output(proc: subprocess.Popen, output_queue):
    last_lines: list[str] = []
    if proc.stdout is not None:
        for raw_line in proc.stdout:
            line = raw_line.rstrip("\r\n")
            if not line:
                continue
            if line.startswith("@@EVENT:"):
                try:
                    event = json.loads(line[len("@@EVENT:") :])
                    output_queue.put(("event", event))
                except ValueError:
                    output_queue.put(("log", line))
            else:
                last_lines.append(line)
                if len(last_lines) > 12:
                    last_lines.pop(0)
                output_queue.put(("log", line))
    rc = proc.wait()
    output_queue.put(("exit", rc, last_lines))
