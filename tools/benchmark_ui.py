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


def benchmark(cycles: int, scale: float | None = None) -> dict:
    # Match the Windows launcher before importing the toolkit.
    if sys.platform == "win32":
        import ctypes
        ctypes.windll.shcore.SetProcessDpiAwareness(1)
    import customtkinter as ctk
    from mirra.ui.app import MirraApp

    if scale is not None:
        dpi = ctypes.windll.user32.GetDpiForSystem() / 96 if sys.platform == "win32" else 1
        ctk.set_widget_scaling(scale / dpi)
        ctk.set_window_scaling(scale / dpi)
    results = {}
    started = time.perf_counter()
    app = MirraApp()
    last_layout = time.perf_counter()

    def layout_changed(event):
        nonlocal last_layout
        last_layout = time.perf_counter()

    app.bind("<Configure>", layout_changed, add="+")
    try:
        # Let the initial native window geometry arrive before recording pixels.
        initial_until = time.perf_counter() + 0.3
        while time.perf_counter() < initial_until:
            app.update()
            time.sleep(0.002)
        app.update()
        results["startup_ms"] = round((time.perf_counter() - started) * 1000, 2)
        results["screen"] = [app.winfo_screenwidth(), app.winfo_screenheight()]
        results["window_pixels"] = [app.winfo_width(), app.winfo_height()]
        results["window_scaling"] = app._get_window_scaling()
        view = app.mode_views["reaction"]
        dashboard, poses = view.reaction_seg.cget("values")

        def measure(name, action, window_change=False):
            started = time.perf_counter()
            action()
            app.update_idletasks()
            app.update()
            # Do not mistake an asynchronous Windows maximize for a completed frame.
            if window_change:
                while time.perf_counter() - started < 2:
                    app.update()
                    now = time.perf_counter()
                    if now - started >= 0.2 and now - last_layout >= 0.05:
                        break
                    time.sleep(0.002)
            results.setdefault(name, []).append(round((time.perf_counter() - started) * 1000, 2))
            # Allow window-manager notifications to arrive before the next action.
            until = time.perf_counter() + 0.15
            while time.perf_counter() < until:
                app.update()
                time.sleep(0.01)

        for _ in range(cycles):
            measure("maximize_dashboard_ms", lambda: app.state("zoomed"), True)
            measure("restore_dashboard_ms", lambda: app.state("normal"), True)
            view.dashboard_scroll.document.yview_moveto(0.35)
            app.update()
            for tick in range(8):
                delta = 120 if tick % 2 == 0 else -120
                measure("scroll_dashboard_ms", lambda delta=delta: view.dashboard_scroll.document.event_generate("<MouseWheel>", delta=delta))
            measure("show_poses_ms", lambda: view._switch_reaction_tab(poses))
            measure("maximize_poses_ms", lambda: app.state("zoomed"), True)
            measure("restore_poses_ms", lambda: app.state("normal"), True)
            measure("show_dashboard_ms", lambda: view._switch_reaction_tab(dashboard))
        return results
    finally:
        app._on_close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cycles", type=int, default=3)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--scale", type=float, help="Effective UI scale, e.g. 1.25 or 2.5; does not change Windows settings")
    args = parser.parse_args()
    if args.cycles < 1:
        parser.error("--cycles must be positive")
    if args.scale is not None and args.scale <= 0:
        parser.error("--scale must be positive")
    results = benchmark(args.cycles, args.scale)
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
