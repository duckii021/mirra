"""Measure idle GUI layout/redraw costs on a Windows desktop, without a camera.

Run: .venv/Scripts/python.exe tools/benchmark_ui.py --output .pytest_cache/ui.json
"""

import argparse
import json
from pathlib import Path
import statistics
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from mirra.ui.app import MirraApp


def benchmark(cycles: int) -> dict:
    results = {}
    started = time.perf_counter()
    app = MirraApp()
    try:
        app.update()
        results["startup_ms"] = round((time.perf_counter() - started) * 1000, 2)
        results["screen"] = [app.winfo_screenwidth(), app.winfo_screenheight()]
        results["window_pixels"] = [app.winfo_width(), app.winfo_height()]
        results["window_scaling"] = app._get_window_scaling()
        view = app.mode_views["reaction"]
        dashboard, poses = view.reaction_seg.cget("values")

        def measure(name, action):
            started = time.perf_counter()
            action()
            app.update_idletasks()
            app.update()
            results.setdefault(name, []).append(round((time.perf_counter() - started) * 1000, 2))
            # Allow window-manager notifications to arrive before the next action.
            until = time.perf_counter() + 0.15
            while time.perf_counter() < until:
                app.update()
                time.sleep(0.01)

        for _ in range(cycles):
            measure("maximize_dashboard_ms", lambda: app.state("zoomed"))
            measure("restore_dashboard_ms", lambda: app.state("normal"))
            measure("show_poses_ms", lambda: view._switch_reaction_tab(poses))
            measure("maximize_poses_ms", lambda: app.state("zoomed"))
            measure("restore_poses_ms", lambda: app.state("normal"))
            measure("show_dashboard_ms", lambda: view._switch_reaction_tab(dashboard))
            measure("show_guide_ms", lambda: app._select_nav("guide"))
            measure("return_reaction_ms", lambda: app._select_nav("reaction"))
        return results
    finally:
        app._on_close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cycles", type=int, default=3)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.cycles < 1:
        parser.error("--cycles must be positive")
    results = benchmark(args.cycles)
    if args.output is not None:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(results, indent=2), encoding="utf-8")
    summary = {
        key: round(statistics.median(value), 2) if key.endswith("_ms") and isinstance(value, list) else value
        for key, value in results.items()
    }
    summary["first_show_poses_ms"] = results["show_poses_ms"][0]
    if len(results["show_poses_ms"]) > 1:
        summary["cached_show_poses_ms"] = round(statistics.median(results["show_poses_ms"][1:]), 2)
    print(json.dumps({"median": summary, "samples": results}, indent=2))


if __name__ == "__main__":
    main()
