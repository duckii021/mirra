"""Resolve a complete optional native worker without importing camera engines."""
from pathlib import Path

from mirra.core import paths


def find_worker(*models: str) -> str | None:
    root = Path(paths.get_app_dir())
    for folder in (root / "MirraCore", root / "dist-native" / "MirraCore"):
        exe = folder / "mirra-core.exe"
        if exe.is_file() and (folder / "libmediapipe.dll").is_file() and all(
            (folder / "models" / model).is_file() for model in models
        ):
            return str(exe)
    return None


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
