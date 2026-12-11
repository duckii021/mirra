import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: card
    property string tag
    property string heading
    property string description
    property string buttonText
    property string actionId
    property color accent: "#6366f1"
    property bool available: true
    signal clicked()
    implicitWidth: 240
    implicitHeight: content.implicitHeight + 32
    color: "#131b2e"
    border.color: "#26344d"
    radius: 12
    ColumnLayout {
        id: content
        anchors.fill: parent
        anchors.margins: 16
        spacing: 10
        Label { text: card.tag; color: card.accent; font.bold: true; font.pixelSize: 11; wrapMode: Text.WordWrap; Layout.fillWidth: true }
        Label { text: card.heading; color: "#f1f5f9"; font.bold: true; font.pixelSize: 16; wrapMode: Text.WordWrap; Layout.fillWidth: true }
        Label { text: card.description; color: "#94a3b8"; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true; Layout.fillHeight: true; verticalAlignment: Text.AlignTop }
        ActionButton { objectName: "start-" + card.actionId; text: card.buttonText; tone: card.accent; enabled: card.available; Layout.fillWidth: true; onClicked: card.clicked() }
    }
}
