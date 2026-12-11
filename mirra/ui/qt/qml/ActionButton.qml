import QtQuick
import QtQuick.Controls

Button {
    id: button
    property color tone: "#1e293b"
    implicitHeight: 38
    implicitWidth: Math.max(90, contentItem.implicitWidth + 28)
    padding: 12
    font.family: "Segoe UI"
    font.pixelSize: 12
    font.bold: true
    opacity: enabled ? 1 : 0.45
    contentItem: Text {
        text: button.text
        font: button.font
        color: "#f1f5f9"
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }
    background: Rectangle {
        radius: 8
        color: button.down ? Qt.darker(button.tone, 1.2) : button.hovered ? Qt.lighter(button.tone, 1.15) : button.tone
        border.color: "#26344d"
    }
}
