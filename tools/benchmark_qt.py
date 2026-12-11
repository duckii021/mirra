"""Measure two presented Qt Quick frames after resize and mouse-wheel events."""

import argparse
import json
import os
from pathlib import Path
import statistics
import sys
import time


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cycles", type=int, default=3)
    parser.add_argument("--factor", type=float, default=1.0, help="Multiplier of Windows display scale; 0.5 makes 250%% become 125%%")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.cycles < 1 or args.factor <= 0:
        parser.error("cycles and factor must be positive")
    os.environ["QT_SCALE_FACTOR"] = str(args.factor)
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
    from PySide6.QtGui import QGuiApplication, QWheelEvent
    from mirra.ui.qt.app import create_engine
    from mirra.ui.qt.bridge import QtController

    app = QGuiApplication([])
    controller = QtController()
    engine = create_engine(controller)
    root = engine.rootObjects()[0]
    frames = [0]
    root.frameSwapped.connect(lambda: frames.__setitem__(0, frames[0] + 1))

    def present(action, size_change=False):
        previous = frames[0]
        size = (root.width(), root.height())
        started = time.perf_counter()
        action()
        while time.perf_counter() - started < 5:
            root.update()
            app.processEvents()
            changed = not size_change or (root.width(), root.height()) != size
            if changed and frames[0] >= previous + 2:
                return round((time.perf_counter() - started) * 1000, 2)
            time.sleep(.001)
        raise RuntimeError("Qt window did not present the requested frames")

    def settle_scroll():
        started = time.perf_counter()
        while time.perf_counter() - started < 2:
            app.processEvents()
            if time.perf_counter() - started > .15 and not flickable.property("moving"):
                return
            time.sleep(.002)

    try:
        present(lambda: None)
        present(root.showMaximized, True)
        present(root.showNormal, True)
        result = {"renderer": root.rendererInterface().graphicsApi().name,
                  "device_pixel_ratio": root.devicePixelRatio(),
                  "logical_window": [root.width(), root.height()],
                  "method": "Wall time until two frameSwapped signals; includes presentation and event pumping, no cProfile. Not directly comparable to Tk quiet-layout timings.",
                  "maximize_ms": [], "restore_ms": [], "wheel_ms": []}
        scroll = root.findChild(QObject, "dashboardScroll")
        flickable = scroll.property("contentItem")
        for cycle in range(args.cycles):
            result["maximize_ms"].append(present(root.showMaximized, True))
            result["restore_ms"].append(present(root.showNormal, True))
            flickable.setProperty("contentY", 160)
            present(lambda: None)
            position = scroll.mapToScene(QPointF(scroll.width() / 2, scroll.height() / 2))
            global_position = QPointF(root.mapToGlobal(position.toPoint()))
            for index in range(8):
                settle_scroll()
                before = flickable.property("contentY")
                event = QWheelEvent(position, global_position, QPoint(), QPoint(0, 120 if index % 2 == 0 else -120),
                                    Qt.MouseButton.NoButton, Qt.KeyboardModifier.NoModifier,
                                    Qt.ScrollPhase.NoScrollPhase, False)
                event.setTimestamp(int(time.monotonic() * 1000))
                result["wheel_ms"].append(present(lambda: QGuiApplication.sendEvent(root, event)))
                settle_scroll()
                if flickable.property("contentY") == before:
                    raise RuntimeError(f"Mouse-wheel sample did not scroll: cycle={cycle} index={index} y={before} accepted={event.isAccepted()} height={flickable.property('height')} content={flickable.property('contentHeight')}")
        result["medians"] = {key: round(statistics.median(result[key]), 2)
                              for key in ("maximize_ms", "restore_ms", "wheel_ms")}
        if args.output:
            args.output.parent.mkdir(parents=True, exist_ok=True)
            args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(result, indent=2))
    finally:
        root.close()
        controller.shutdown()


if __name__ == "__main__":
    main()
