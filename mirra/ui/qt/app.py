"""Primary Qt Quick desktop frontend."""

from pathlib import Path
import sys

from PySide6.QtCore import QTimer, QUrl
from PySide6.QtGui import QGuiApplication, QIcon
from PySide6.QtQml import QQmlApplicationEngine
from PySide6.QtQuick import QQuickWindow
from PySide6.QtQuickControls2 import QQuickStyle

from mirra.core.paths import get_bundle_dir
from .bridge import QtController


def create_engine(controller: QtController) -> QQmlApplicationEngine:
    if QQuickStyle.name() != "Basic":
        QQuickStyle.setStyle("Basic")
    engine = QQmlApplicationEngine()
    engine.controller = controller
    engine.rootContext().setContextProperty("bridge", controller)
    engine.load(QUrl.fromLocalFile(str(Path(__file__).parent / "qml" / "Main.qml")))
    if not engine.rootObjects():
        raise RuntimeError("Không tải được giao diện Qt Quick")
    if not isinstance(engine.rootObjects()[0], QQuickWindow):
        raise RuntimeError("Qt frontend did not create a Quick window")
    return engine


def run_gui(initial_mode: str = "reaction") -> None:
    app = QGuiApplication([sys.argv[0]])
    app.setApplicationName("Mirra")
    app.setWindowIcon(QIcon(str(Path(get_bundle_dir()) / "build_assets/app.ico")))
    controller = QtController(initial_mode=initial_mode)
    engine = create_engine(controller)
    app.aboutToQuit.connect(controller.shutdown)
    root = engine.rootObjects()[0]
    def describe_renderer():
        api = root.rendererInterface().graphicsApi()
        controller._log(f"Qt Quick renderer: {api.name}")
    QTimer.singleShot(500, describe_renderer)
    sys.exit(app.exec())


def main() -> None:
    run_gui()
