"""Unified entry point for Mirra desktop GUI, mode CLI, and background worker process."""

import argparse
import sys

from mirra.modes import DEFAULT_MODE_ID, get_mode


def main(argv: list[str] | None = None) -> None:
    args = list(sys.argv[1:] if argv is None else argv)

    pre = argparse.ArgumentParser(add_help=False)
    pre.add_argument("--mode", default=DEFAULT_MODE_ID)
    pre.add_argument("--ui", choices=("qt",), default="qt")
    known, rest = pre.parse_known_args(args)

    cli_flags = {"--worker", "--calibrate", "--no-vcam", "--no-calibration", "--skip-check", "-h", "--help"}
    is_cli = any(arg in cli_flags or arg.startswith(("--camera", "--size")) for arg in rest)
    if is_cli:
        try:
            mode = get_mode(known.mode)
        except KeyError as exc:
            sys.exit(str(exc))
        mode.run_cli(rest)
        return

    from mirra.ui.qt.app import run_gui

    run_gui(initial_mode=known.mode if known.mode else DEFAULT_MODE_ID)


if __name__ == "__main__":
    main()
