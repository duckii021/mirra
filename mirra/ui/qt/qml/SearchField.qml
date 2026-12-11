import QtQuick
import QtQuick.Controls

TextField {
    id: control
    implicitHeight: 38
    leftPadding: 36
    rightPadding: clearButton.visible ? 36 : 12
    color: "#f1f5f9"
    placeholderTextColor: "#7f90ab"
    selectionColor: "#4f46e5"
    selectedTextColor: "#ffffff"
    font.family: "Segoe UI"
    font.pixelSize: 12
    selectByMouse: true
    hoverEnabled: true
    Accessible.name: placeholderText
    background: Rectangle {
        radius: 8
        color: control.activeFocus ? "#131e32" : "#0f1829"
        border.width: control.activeFocus ? 2 : 1
        border.color: control.activeFocus ? "#818cf8" : control.hovered ? "#475569" : "#2b3a53"
    }
    Item {
        x: 12; anchors.verticalCenter: parent.verticalCenter
        width: 16; height: 16
        Rectangle { x: 1; y: 1; width: 10; height: 10; radius: 5; color: "transparent"; border.width: 1.5; border.color: "#94a3b8" }
        Rectangle { x: 10; y: 11; width: 6; height: 1.5; rotation: 45; radius: 1; color: "#94a3b8" }
    }
    ToolButton {
        id: clearButton
        visible: control.text.length > 0
        anchors.right: parent.right; anchors.rightMargin: 5
        anchors.verticalCenter: parent.verticalCenter
        width: 28; height: 28
        Accessible.name: "Xóa tìm kiếm"
        text: "×"
        contentItem: Text { text: clearButton.text; color: "#cbd5e1"; font.pixelSize: 20; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
        background: Rectangle { radius: 5; color: clearButton.hovered ? "#293750" : "transparent" }
        onClicked: { control.clear(); control.forceActiveFocus(); control.textEdited() }
        ToolTip.visible: hovered
        ToolTip.text: "Xóa tìm kiếm"
    }
}
