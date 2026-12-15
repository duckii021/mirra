import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import "." as MirraControls

ApplicationWindow {
    id: window
    objectName: "mirraQtWindow"
    visible: true
    width: 1160
    height: 790
    minimumWidth: 1020
    minimumHeight: 680
    title: "Mirra"
    color: "#0b0f19"
    font.family: "Segoe UI"
    font.pixelSize: 13
    palette.window: "#0b0f19"
    palette.base: "#0c1220"
    palette.text: "#f1f5f9"
    palette.windowText: "#f1f5f9"
    palette.button: "#1e293b"
    palette.buttonText: "#f1f5f9"
    palette.highlight: "#6366f1"
    property int activeTab: 0
    property string search: ""
    property string category: "Tất cả"
    onActiveChanged: if (!active) bridge.controls.command("fog_hold", {active: false})
    property var visiblePoses: bridge.poses.filter(function(p) {
        return (category === "Tất cả" || p.category === category)
            && (p.title + " " + p.howTo).toLowerCase().indexOf(search.toLowerCase()) >= 0
    })
    function runAction(action) {
        bridge.requestAction(action)
    }
    Connections {
        target: bridge
        function onCalibrationRequested(action) {
            calibrationDialog.pendingAction = action
            calibrationDialog.open()
        }
        function onErrorRaised(message) {
            errorText.text = message
            errorDialog.open()
        }
        function onSaveFileRequested(nameFilter) {
            saveDialog.nameFilters = [nameFilter]
            saveDialog.open()
        }
        function onFormatConfirmationRequested(width, height) {
            formatText.text = "Camera trả về " + width + "×" + height + ". Dùng kích thước thực tế này cho Preview, PNG và Camera Ảo?"
            formatDialog.open()
        }
        function onContentChanged() {
            if (bridge.poses.length === 0) window.activeTab = 0
            if (!bridge.poses.some(p => p.category === window.category)) window.category = "Tất cả"
        }
    }
    FileDialog {
        id: saveDialog
        title: "Lưu ảnh PNG"
        fileMode: FileDialog.SaveFile
        defaultSuffix: "png"
        onAccepted: bridge.completeFileSave(selectedFile.toString())
        onRejected: bridge.completeFileSave("")
    }
    Dialog {
        id: formatDialog
        anchors.centerIn: parent
        title: "Xác nhận độ phân giải camera"
        width: Math.min(540, window.width - 80)
        modal: true
        standardButtons: Dialog.Yes | Dialog.No
        contentItem: Label { id: formatText; wrapMode: Text.WordWrap }
        onAccepted: bridge.confirmFormat(true)
        onRejected: bridge.confirmFormat(false)
    }
    Dialog {
        id: errorDialog
        anchors.centerIn: parent
        title: "Không thể thực hiện thao tác"
        width: Math.min(560, window.width - 80)
        modal: true
        standardButtons: Dialog.Ok
        contentItem: Label { id: errorText; wrapMode: Text.WordWrap }
    }
    Dialog {
        id: calibrationDialog
        property string pendingAction: "preview"
        anchors.centerIn: parent
        title: "Chưa hiệu chỉnh"
        modal: true
        width: 460
        contentItem: Label { text: "Chế độ này chưa được hiệu chỉnh. Hiệu chỉnh trước giúp hoạt động phù hợp với bạn. Bạn muốn hiệu chỉnh hay tiếp tục?"; wrapMode: Text.WordWrap }
        footer: DialogButtonBox {
            Button { text: "Hiệu chỉnh"; DialogButtonBox.buttonRole: DialogButtonBox.ActionRole; onClicked: { calibrationDialog.close(); bridge.startAction("calibrate") } }
            Button { text: "Tiếp tục"; DialogButtonBox.buttonRole: DialogButtonBox.ActionRole; onClicked: { calibrationDialog.close(); bridge.skipCalibration(calibrationDialog.pendingAction) } }
            Button { text: "Hủy"; DialogButtonBox.buttonRole: DialogButtonBox.RejectRole }
        }
    }
    RowLayout {
        anchors.fill: parent
        spacing: 0
        Rectangle {
            color: "#0e1422"
            border.color: "#22304d"
            Layout.preferredWidth: 220
            Layout.fillHeight: true
            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 16
                spacing: 14
                RowLayout {
                    Image { source: bridge.logoUrl; sourceSize.width: 64; sourceSize.height: 64; Layout.preferredWidth: 32; Layout.preferredHeight: 32; fillMode: Image.PreserveAspectFit }
                    Label { text: "Mirra"; color: "#f1f5f9"; font.pixelSize: 22; font.bold: true }
                    Rectangle { color: "#312e81"; radius: 7; implicitWidth: versionLabel.implicitWidth + 20; implicitHeight: 29
                        Label { id: versionLabel; anchors.centerIn: parent; text: "v" + bridge.version; color: "#c7d2fe"; font.pixelSize: 11; font.bold: true }
                    }
                }
                Label { text: "Studio hiệu ứng hình ảnh"; color: "#94a3b8"; font.pixelSize: 11 }
                Item { Layout.preferredHeight: 16 }
                Label { text: "CHẾ ĐỘ ỨNG DỤNG"; color: "#64748b"; font.bold: true; font.pixelSize: 10 }
                Repeater {
                    model: bridge.modes
                    ActionButton {
                        required property var modelData
                        text: modelData.name
                        tone: bridge.modeId === modelData.modeId ? "#6366f1" : "#1e293b"
                        Layout.fillWidth: true
                        enabled: !bridge.running
                        onClicked: { bridge.selectMode(modelData.modeId); window.activeTab = 0; window.search = ""; window.category = "Tất cả" }
                    }
                }
                Item { Layout.fillHeight: true }
                Label { text: bridge.modes.length + " chế độ sẵn sàng"; color: "#64748b"; font.pixelSize: 11 }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.margins: 14
            spacing: 10
            Rectangle {
                color: "#0f1524"; border.color: "#22304d"; radius: 12
                Layout.fillWidth: true; Layout.preferredHeight: 88
                RowLayout {
                    anchors.fill: parent; anchors.margins: 16; spacing: 12
                    ColumnLayout {
                        Layout.fillWidth: true
                        Label { text: bridge.modeName; color: "#f1f5f9"; font.pixelSize: 21; font.bold: true }
                        Label { text: bridge.tagline; color: "#94a3b8"; font.pixelSize: 12; elide: Text.ElideRight; Layout.fillWidth: true }
                    }
                    Label { text: bridge.calibrated ? "Hiệu chỉnh: Đã lưu" : "Hiệu chỉnh: Chưa lưu"; color: bridge.calibrated ? "#34d399" : "#fbbf24"; visible: bridge.supportsCalibration; font.pixelSize: 11 }
                    Label { text: bridge.driverText; color: "#34d399"; font.pixelSize: 11 }
                    ActionButton { text: "Cài Driver"; enabled: !bridge.running && !bridge.driverBusy; onClicked: bridge.changeDriver(true) }
                }
            }
            RowLayout {
                spacing: 6
                ActionButton { text: "Bảng điều khiển"; Layout.fillWidth: true; tone: window.activeTab === 0 ? "#6366f1" : "#131b2e"; onClicked: window.activeTab = 0 }
                ActionButton { text: bridge.poses.length + " Biểu cảm"; Layout.fillWidth: true; visible: bridge.poses.length > 0; tone: window.activeTab === 1 ? "#6366f1" : "#131b2e"; onClicked: window.activeTab = 1 }
            }
            StackLayout {
                currentIndex: window.activeTab
                Layout.fillWidth: true
                Layout.fillHeight: true
                ColumnLayout {
                    spacing: 8
                    RowLayout {
                        Label { text: "● " + bridge.status; color: "#34d399"; Layout.fillWidth: true; elide: Text.ElideRight }
                        ActionButton { text: "HUD (d)"; enabled: bridge.streaming; onClicked: bridge.sendCommand("hud") }
                        ActionButton { text: "Đo lại (c)"; visible: bridge.supportsCalibration; enabled: bridge.streaming; onClicked: bridge.sendCommand("recalibrate") }
                        ActionButton {
                            id: shortcutButton
                            objectName: "shortcutButton"
                            text: bridge.shortcutText
                            tone: bridge.shortcutActive ? "#6366f1" : "#1e293b"
                            visible: bridge.supportsShortcut
                            enabled: bridge.shortcutEnabled
                            onClicked: bridge.sendCommand("shortcut")
                            Shortcut {
                                sequence: "T"
                                autoRepeat: false
                                enabled: shortcutButton.visible && shortcutButton.enabled
                                onActivated: bridge.sendCommand("shortcut")
                            }
                        }
                        ActionButton {
                            id: lockButton
                            objectName: "lockButton"
                            text: bridge.locked ? "Mở khóa (L)" : "Khóa (L)"
                            tone: bridge.locked ? "#d97706" : "#1e293b"
                            visible: bridge.supportsLock
                            enabled: bridge.streaming && bridge.useNative
                            onClicked: bridge.sendCommand("lock")
                            Shortcut {
                                sequence: "L"
                                autoRepeat: false
                                enabled: lockButton.visible && lockButton.enabled
                                onActivated: bridge.sendCommand("lock")
                            }
                        }
                        ActionButton { text: "Dừng"; tone: "#dc2626"; enabled: bridge.running; onClicked: bridge.stop() }
                    }
                    ScrollView {
                        id: dashboard
                        objectName: "dashboardScroll"
                        Layout.fillWidth: true; Layout.fillHeight: true
                        clip: true
                        contentWidth: availableWidth
                        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
                        ColumnLayout {
                            width: dashboard.availableWidth
                            spacing: 16
                            MirrorSwitch {
                                objectName: "nativeEngine"
                                ToolTip.text: checked ? "Chuyển về engine cũ (Python)" : "Chạy bằng Rust Core (mặc định)"
                                visible: bridge.nativeAvailable && !bridge.nativeOnly
                                enabled: !bridge.running
                                checked: bridge.useNative
                                text: "Dùng Rust Core  ·  Camera Ảo qua Unity Video Capture"
                                onToggled: bridge.setUseNative(checked)
                            }
                            Rectangle {
                                objectName: "nativeMissingBanner"
                                visible: bridge.nativeOnly && !bridge.nativeAvailable
                                Layout.fillWidth: true
                                implicitHeight: nativeMissingLabel.implicitHeight + 20
                                color: "#2b1d12"; border.color: "#d97706"; radius: 10
                                Label {
                                    id: nativeMissingLabel
                                    anchors.fill: parent; anchors.margins: 10
                                    text: "Chế độ này chạy trên Mirra Rust Core nhưng chưa tìm thấy MirraCore/mirra-core.exe hoặc model đi kèm. Hãy chạy build_core.ps1 hoặc dùng bản phát hành có kèm MirraCore."
                                    color: "#fcd34d"; font.pixelSize: 12; wrapMode: Text.WordWrap
                                }
                            }
                            RowLayout {
                                Layout.fillWidth: true; spacing: 12
                                Repeater {
                                    model: bridge.actions
                                    ActionCard {
                                        required property var modelData
                                        Layout.fillWidth: true; Layout.fillHeight: true
                                        actionId: modelData.actionId
                                        tag: modelData.tag; heading: modelData.title; description: modelData.description
                                        buttonText: modelData.buttonText; accent: modelData.accent
                                        available: !bridge.running && !bridge.probeBusy && !bridge.driverBusy && (!bridge.nativeOnly || bridge.nativeAvailable)
                                        onClicked: window.runAction(modelData.actionId)
                                    }
                                }
                            }
                            Loader {
                                Layout.fillWidth: true
                                active: bridge.controlsUrl.length > 0
                                visible: active
                                source: bridge.controlsUrl
                            }
                            Repeater {
                                model: bridge.guide
                                Rectangle {
                                    required property var modelData
                                    required property int index
                                    Layout.fillWidth: true
                                    implicitHeight: guideColumn.implicitHeight + 28
                                    color: "#131b2e"; border.color: "#22304d"; radius: 12
                                    ColumnLayout {
                                        id: guideColumn
                                        anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
                                        anchors.margins: 14; spacing: 10
                                        Label { text: modelData.title; color: "#f1f5f9"; font.pixelSize: 16; font.bold: true; Layout.fillWidth: true; wrapMode: Text.WordWrap }
                                        Label { text: modelData.body; color: "#94a3b8"; font.pixelSize: 13; Layout.fillWidth: true; wrapMode: Text.WordWrap }
                                        RowLayout {
                                            visible: index === 0
                                            ActionButton { text: "Cài Driver"; enabled: !bridge.running && !bridge.driverBusy; onClicked: bridge.changeDriver(true) }
                                            ActionButton { text: "Gỡ Driver"; enabled: !bridge.running && !bridge.driverBusy; onClicked: bridge.changeDriver(false) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                ColumnLayout {
                    RowLayout {
                        StyledComboBox { model: ["Tất cả"].concat(bridge.poses.map(p => p.category).filter((v, i, a) => a.indexOf(v) === i)); currentIndex: Math.max(0, model.indexOf(window.category)); onActivated: window.category = currentText }
                        MirraControls.SearchField { placeholderText: "Tìm biểu cảm…"; text: window.search; Layout.fillWidth: true; onTextEdited: window.search = text }
                        ActionButton { text: "Làm mới ảnh"; onClicked: bridge.reloadAssets() }
                        Label { text: window.visiblePoses.length + " biểu cảm"; color: "#94a3b8" }
                    }
                    ScrollView {
                        id: poseScroll
                        objectName: "poseScroll"
                        Layout.fillWidth: true; Layout.fillHeight: true; clip: true
                        contentWidth: availableWidth
                        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
                        GridLayout {
                            width: poseScroll.availableWidth
                            columns: 2; columnSpacing: 12; rowSpacing: 12
                            Repeater {
                                model: window.visiblePoses
                                Rectangle {
                                    required property var modelData
                                    Layout.fillWidth: true
                                    implicitWidth: 280
                                    implicitHeight: poseColumn.implicitHeight + 28
                                    color: "#131b2e"; border.color: "#22304d"; radius: 12
                                    ColumnLayout {
                                        id: poseColumn
                                        anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 14; spacing: 10
                                        RowLayout {
                                            Image { source: modelData.imageUrl; sourceSize.width: 96; sourceSize.height: 96; asynchronous: true; cache: true; fillMode: Image.PreserveAspectFit; Layout.preferredWidth: 76; Layout.preferredHeight: 76 }
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                Label { text: modelData.title; color: "#f1f5f9"; font.bold: true; Layout.fillWidth: true; wrapMode: Text.WordWrap }
                                                Label { text: modelData.category + " · Phím " + modelData.key; color: "#94a3b8"; font.pixelSize: 11 }
                                            }
                                        }
                                        Label { text: modelData.howTo; color: "#94a3b8"; Layout.fillWidth: true; wrapMode: Text.WordWrap; font.pixelSize: 12 }
                                        ActionButton { text: "Thử 2s"; enabled: bridge.streaming; onClicked: bridge.sendCommand("test:" + modelData.poseId) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            RowLayout {
                Label { text: "Webcam:"; color: "#94a3b8" }
                StyledComboBox { objectName: "cameraPicker"; Layout.preferredWidth: 125; model: bridge.cameras; textRole: "label"; valueRole: "cameraIndex"; currentIndex: bridge.cameraSelectionIndex; enabled: !bridge.running && !bridge.probeBusy; onActivated: bridge.setCamera(currentValue) }
                ActionButton { objectName: "probeButton"; Layout.preferredWidth: 82; text: bridge.probeBusy ? "Đang dò…" : "Tìm Cam"; enabled: !bridge.running && !bridge.probeBusy && !bridge.driverBusy; onClicked: bridge.probeCameras() }
                Label { text: "Độ phân giải:"; color: "#94a3b8" }
                StyledComboBox { objectName: "sizePicker"; Layout.preferredWidth: 120; model: bridge.videoSizes; currentIndex: Math.max(0, model.indexOf(bridge.videoSize)); enabled: !bridge.running && !bridge.probeBusy; onActivated: bridge.setVideoSize(currentText) }
                MirrorSwitch { text: "Lật gương"; checked: bridge.mirror; enabled: !bridge.running; onToggled: bridge.setMirror(checked) }
                Item { Layout.fillWidth: true }
                ActionButton { objectName: "assetsButton"; text: "Mở assets"; visible: bridge.hasAssets; onClicked: bridge.openAssets() }
            }
            Rectangle {
                color: "#131b2e"; border.color: "#22304d"; radius: 12
                Layout.fillWidth: true; Layout.preferredHeight: 170
                ColumnLayout {
                    anchors.fill: parent; anchors.margins: 12
                    RowLayout {
                        Label { text: "Nhật ký hoạt động (Logs)"; color: "#f1f5f9"; font.bold: true; Layout.fillWidth: true }
                        ActionButton { text: "Sao chép"; onClicked: bridge.copyLogs() }
                        ActionButton { text: "Xóa Log"; onClicked: bridge.clearLogs() }
                    }
                    ScrollView {
                        id: logScroll
                        Layout.fillWidth: true; Layout.fillHeight: true; clip: true
                        contentWidth: availableWidth
                        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
                        TextArea { objectName: "logText"; width: logScroll.availableWidth; text: bridge.logs; onTextChanged: cursorPosition = length; readOnly: true; color: "#94a3b8"; font.family: "Consolas"; font.pixelSize: 11; wrapMode: Text.Wrap; selectByMouse: true; background: Rectangle { color: "#0c1220"; radius: 6 } }
                    }
                }
            }
        }
    }
}
