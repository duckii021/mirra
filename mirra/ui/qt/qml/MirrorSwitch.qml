import QtQuick
import QtQuick.Controls

Switch {
    id: control
    implicitHeight: 38
    implicitWidth: contentItem.implicitWidth
    padding: 0
    spacing: 9
    hoverEnabled: true
    opacity: enabled ? 1 : 0.45
    font.family: "Segoe UI"
    font.pixelSize: 12
    indicator: Rectangle {
        implicitWidth: 38; implicitHeight: 22
        y: (control.height - height) / 2
        radius: 11
        color: control.checked ? (control.hovered ? "#818cf8" : "#6366f1") : (control.hovered ? "#475569" : "#334155")
        border.color: control.activeFocus ? "#c7d2fe" : control.checked ? "#818cf8" : "#52617a"
        border.width: control.activeFocus ? 2 : 1
        Rectangle {
            x: control.checked ? parent.width - width - 3 : 3
            y: 3
            width: 16; height: 16; radius: 8
            color: control.checked ? "#ffffff" : "#cbd5e1"
            Behavior on x { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
        }
    }
    contentItem: Text {
        text: control.text
        font: control.font
        color: control.checked ? "#e2e8f0" : "#94a3b8"
        leftPadding: control.indicator.width + control.spacing
        verticalAlignment: Text.AlignVCenter
    }
    ToolTip.visible: hovered
    ToolTip.text: checked ? "Lật gương: Bật" : "Lật gương: Tắt"
}
