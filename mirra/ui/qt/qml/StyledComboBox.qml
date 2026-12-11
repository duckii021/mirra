import QtQuick
import QtQuick.Controls

ComboBox {
    id: control
    implicitHeight: 38
    implicitWidth: 148
    leftPadding: 12
    rightPadding: 30
    font.family: "Segoe UI"
    font.pixelSize: 12
    hoverEnabled: true
    opacity: enabled ? 1 : 0.45
    Accessible.name: displayText

    contentItem: Text {
        text: control.displayText
        font: control.font
        color: "#e2e8f0"
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }
    indicator: Item {
        x: control.width - width - 12
        y: (control.height - height) / 2
        width: 10; height: 6
        rotation: control.popup.visible ? 180 : 0
        Behavior on rotation { NumberAnimation { duration: 120 } }
        Rectangle { x: 0; y: 1; width: 6; height: 2; radius: 1; rotation: 45; color: "#94a3b8" }
        Rectangle { x: 4; y: 1; width: 6; height: 2; radius: 1; rotation: -45; color: "#94a3b8" }
    }
    background: Rectangle {
        radius: 8
        color: control.down ? "#1e293b" : control.hovered ? "#19243a" : "#111b2d"
        border.width: control.activeFocus ? 2 : 1
        border.color: control.activeFocus || control.popup.visible ? "#818cf8" : control.hovered ? "#475569" : "#2b3a53"
    }
    delegate: ItemDelegate {
        id: option
        required property int index
        required property var modelData
        width: control.popup.availableWidth
        height: 38
        highlighted: control.highlightedIndex === index
        text: control.textRole ? modelData[control.textRole] : modelData
        contentItem: Text {
            text: option.text
            font: control.font
            color: option.index === control.currentIndex ? "#c7d2fe" : "#e2e8f0"
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        background: Rectangle {
            radius: 6
            color: option.highlighted ? "#28345a" : option.hovered ? "#1e293b" : "transparent"
        }
    }
    popup: Popup {
        y: control.height + 6
        width: control.width
        padding: 5
        implicitHeight: Math.min(contentItem.implicitHeight + 10, 240)
        margins: 8
        contentItem: ListView {
            clip: true
            implicitHeight: contentHeight
            model: control.popup.visible ? control.delegateModel : null
            currentIndex: control.highlightedIndex
            highlightMoveDuration: 0
            ScrollIndicator.vertical: ScrollIndicator { }
        }
        background: Rectangle { radius: 10; color: "#131e32"; border.color: "#3b4b68" }
        enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 100 } }
        exit: Transition { NumberAnimation { property: "opacity"; from: 1; to: 0; duration: 80 } }
    }
}
