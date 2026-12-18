"""Resolve and query the Mirra Rust Core binary without importing camera engines."""
import json
from pathlib import Path
import subprocess

from mirra.core import paths

_EVENT_PREFIX = "@@EVENT:"
_PREFERRED_SIZES = ("1280x720", "1920x1080", "640x480", "2560x1440", "3840x2160")


def _core_folders() -> tuple[Path, Path]:
    root = Path(paths.get_app_dir())
    return (root / "MirraCore", root / "dist-native" / "MirraCore")


def find_core_exe() -> str | None:
    """Locate mirra-core.exe alongside libmediapipe.dll without requiring model files."""
    for folder in _core_folders():
        exe = folder / "mirra-core.exe"
        if exe.is_file():
            return str(exe)
    return None


def find_worker(*models: str) -> str | None:
    for folder in _core_folders():
        exe = folder / "mirra-core.exe"
        if exe.is_file() and (folder / "libmediapipe.dll").is_file() and all(
            (folder / "models" / model).is_file() for model in models
        ):
            return str(exe)
    return None


def _run_core_events(exe: str, args: list[str], timeout: float = 10.0) -> tuple[int, list[dict]]:
    flags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
    try:
        result = subprocess.run(
            [exe, *args],
            cwd=paths.get_app_dir(),
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout,
            creationflags=flags,
        )
    except (OSError, subprocess.SubprocessError):
        return (1, [])
    return (result.returncode, _parse_event_lines(result.stdout))


def _run_core_json_lines(exe: str, args: list[str], timeout: float = 10.0) -> list[dict]:
    returncode, events = _run_core_events(exe, args, timeout=timeout)
    return events if returncode == 0 else []


def _parse_event_lines(stdout: str) -> list[dict]:
    events = []
    for line in stdout.splitlines():
        if not line.startswith(_EVENT_PREFIX):
            continue
        try:
            payload = json.loads(line[len(_EVENT_PREFIX):])
        except ValueError:
            continue
        if isinstance(payload, dict):
            events.append(payload)
    return events


def parse_native_cameras(stdout: str) -> list[dict]:
    """Parse `@@EVENT:{"type":"camera",...}` records emitted by `mirra-core --list`."""
    return [item for item in _parse_event_lines(stdout) if item.get("type") == "camera"]


def probe_native_cameras(exe: str | None = None, timeout: float = 10.0) -> list[dict]:
    """Query Media Foundation cameras and their native formats via `mirra-core --list`."""
    worker = exe or find_core_exe()
    if not worker:
        return []
    return [item for item in _run_core_json_lines(worker, ["--list"], timeout=timeout) if item.get("type") == "camera"]


def probe_native_formats(camera_index: int, exe: str | None = None, timeout: float = 10.0) -> list[str]:
    """Return deduplicated WIDTHxHEIGHT modes for `camera_index` ordered by common presets."""
    target = next((cam for cam in probe_native_cameras(exe=exe, timeout=timeout) if cam.get("index") == camera_index), None)
    if not target or target.get("error"):
        return []
    raw_formats = target.get("formats") or []
    sizes: list[str] = []
    seen: set[str] = set()
    for entry in raw_formats:
        if not isinstance(entry, (list, tuple)) or len(entry) < 2:
            continue
        try:
            w, h = int(entry[0]), int(entry[1])
        except (TypeError, ValueError):
            continue
        if w <= 0 or h <= 0:
            continue
        label = f"{w}x{h}"
        if label not in seen:
            seen.add(label)
            sizes.append(label)
    priority = {size: idx for idx, size in enumerate(_PREFERRED_SIZES)}
    sizes.sort(key=lambda s: (0, priority[s]) if s in priority else (1, s))
    return sizes


def inspect_native(app_dir: str | None = None, exe: str | None = None, timeout: float = 10.0) -> dict | None:
    """Query Mirra Core `--inspect` metadata without importing camera or detector libraries."""
    worker = exe or find_core_exe()
    if not worker:
        return None
    args = ["--inspect", "--app-dir", app_dir or paths.get_app_dir()]
    return next((item for item in _run_core_json_lines(worker, args, timeout=timeout) if item.get("type") == "inspect"), None)


def driver_status_native(exe: str | None = None, timeout: float = 10.0) -> dict | None:
    """Query Windows virtual-camera driver state via `mirra-core --driver-status`."""
    worker = exe or find_core_exe()
    if not worker:
        return None
    return next((item for item in _run_core_json_lines(worker, ["--driver-status"], timeout=timeout) if item.get("type") == "driver_status"), None)


def save_fog_config_native(
    patch: dict,
    app_dir: str | None = None,
    *,
    reset: bool = False,
    exe: str | None = None,
    timeout: float = 10.0,
) -> dict | None:
    """Validate and persist a Fog Mirror settings patch via `mirra-core --fog-config-set`."""
    worker = exe or find_core_exe()
    if not worker:
        return None
    args = ["--fog-config-set", json.dumps(patch, allow_nan=False)]
    if reset:
        args.append("--reset")
    args.extend(["--app-dir", app_dir or paths.get_app_dir()])
    returncode, events = _run_core_events(worker, args, timeout=timeout)
    err = next((item.get("message") for item in events if item.get("type") == "error"), None)
    if returncode != 0 or err:
        raise ValueError(err or f"mirra-core --fog-config-set failed ({returncode})")
    return next((item.get("data") for item in events if item.get("type") == "fog_config"), None)


def run_native_cli(mode_id: str, models: tuple[str, ...], argv: list[str] | None = None) -> None:
    import argparse
    import subprocess
    import sys

    parser = argparse.ArgumentParser(
        prog=f"mirra --mode {mode_id}",
        description=f"Run {mode_id} on Mirra Rust Core.",
    )
    parser.add_argument("--camera", type=int, default=0)
    parser.add_argument("--size", default="1280x720")
    parser.add_argument("--no-flip", action="store_true")
    parser.add_argument("--no-vcam", action="store_true")
    parser.add_argument("--worker", action="store_true")
    parser.add_argument("--skip-check", action="store_true")
    args = parser.parse_args(argv)

    worker = find_worker(*models)
    if not worker:
        sys.exit(
            f"Chế độ {mode_id} yêu cầu MirraCore (Rust Core). "
            "Hãy chạy build_core.ps1 hoặc dùng bản phát hành có kèm MirraCore."
        )
    cmd = [worker, "--mode", mode_id, "--camera", str(args.camera), "--size", args.size]
    if args.worker:
        cmd.append("--worker")
    if args.no_flip:
        cmd.append("--no-flip")
    if not args.no_vcam:
        cmd.append("--vcam")
    raise SystemExit(subprocess.call(cmd, cwd=paths.get_app_dir()))
