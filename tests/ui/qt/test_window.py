"""Exercise the real QML scene rather than checking QML source text."""

import time
import pytest

pytest.importorskip("PySide6")
from PySide6.QtCore import QMetaObject, QObject, QPoint, QPointF, Qt
from PySide6.QtGui import QGuiApplication, QWheelEvent


def settle(app, duration=.2):
    deadline = time.monotonic() + duration
    while time.monotonic() < deadline:
        app.processEvents()
        time.sleep(.005)


def find_visual_item(item, name):
    if item.objectName() == name:
        return item
    for child in item.childItems():
        found = find_visual_item(child, name)
        if found is not None:
            return found
    return None


def test_qml_scroll_resize_and_filter_use_real_content(qt_app):
    from mirra.ui.qt.bridge import QtController
    from mirra.ui.qt.app import create_engine
    controller = QtController()
    engine = create_engine(controller)
    root = engine.rootObjects()[0]
    try:
        settle(qt_app)
        scroll = root.findChild(QObject, "dashboardScroll")
        assert scroll is not None
        flickable = scroll.property("contentItem")
        assert flickable.property("contentHeight") > flickable.property("height")
        flickable.setProperty("contentY", 160)
        settle(qt_app)
        assert flickable.property("contentY") > 0
        position = scroll.mapToScene(QPointF(scroll.width() / 2, scroll.height() / 2))
        event = QWheelEvent(position, QPointF(root.mapToGlobal(position.toPoint())), QPoint(), QPoint(0, -120),
                            Qt.MouseButton.NoButton, Qt.KeyboardModifier.NoModifier,
                            Qt.ScrollPhase.NoScrollPhase, False)
        event.setTimestamp(int(time.monotonic() * 1000))
        before = flickable.property("contentY")
        QGuiApplication.sendEvent(root, event)
        settle(qt_app)
        assert flickable.property("contentY") > before
        for width, height in ((1020, 680), (1500, 950), (1160, 790)):
            root.resize(width, height)
            settle(qt_app)
            assert flickable.property("contentWidth") <= flickable.property("width") + 1
            for name in ("cameraPicker", "probeButton", "sizePicker", "assetsButton"):
                control = root.findChild(QObject, name)
                position = control.mapToScene(QPointF(0, 0))
                assert position.x() >= 0 and position.x() + control.width() <= root.width() + 1
                assert position.y() + control.height() <= root.height()
        root.setProperty("activeTab", 1)
        root.setProperty("search", "not-a-matching-expression")
        settle(qt_app)
        assert root.property("visiblePoses").toVariant() == []
        root.setProperty("search", "")
        settle(qt_app)
        assert len(root.property("visiblePoses").toVariant()) == 14
        root.setProperty("activeTab", 0)
        settle(qt_app)
        assert flickable.property("contentY") > 0
    finally:
        root.close()
        controller.shutdown()
        engine.deleteLater()
        settle(qt_app, .05)


def test_action_button_dispatches_through_mode_metadata(qt_app, monkeypatch):
    from dataclasses import replace
    from mirra.modes import MODE_REGISTRY
    from mirra.ui.qt.bridge import QtController
    from mirra.ui.qt.app import create_engine
    mode = replace(MODE_REGISTRY[0], load_calibration_info=lambda root: {"calibrated": True})
    controller = QtController(mode_specs=(mode,))
    launches = []
    monkeypatch.setattr(controller, "startAction", launches.append)
    engine = create_engine(controller)
    root = engine.rootObjects()[0]
    try:
        settle(qt_app)
        button = find_visual_item(root.contentItem(), "start-preview")
        assert button is not None
        assert QMetaObject.invokeMethod(button, "clicked")
        settle(qt_app)
        assert launches == ["preview"]
    finally:
        root.close()
        controller.shutdown()
        engine.deleteLater()
        settle(qt_app, .05)
