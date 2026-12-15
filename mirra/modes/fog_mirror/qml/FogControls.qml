import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../../../ui/qt/qml" as Mirra

ColumnLayout {
    id: root
    property var controls: bridge.controls
    spacing: 14
    component Setting: ColumnLayout {
        id: setting
        required property string settingKey
        required property string caption
        property real lower: 0
        property real upper: 1
        property real increment: 0.01
        property int precision: 2
        Layout.fillWidth: true
        spacing: 4
        RowLayout {
            Label { text: setting.caption; color: "#cbd5e1"; Layout.fillWidth: true; font.pixelSize: 12 }
            Label { text: Number(root.controls.values[setting.settingKey] || 0).toFixed(setting.precision); color: "#a5b4fc"; font.pixelSize: 12 }
        }
        Slider {
            id: slider
            objectName: "fog-" + setting.settingKey
            Layout.fillWidth: true
            from: setting.lower; to: setting.upper; stepSize: setting.increment
            value: root.controls.values[setting.settingKey] || 0
            onMoved: { let patch = {}; patch[setting.settingKey] = value; root.controls.update(patch) }
            onPressedChanged: if (!pressed) root.controls.flushUpdates()
            background: Rectangle { x: slider.leftPadding; y: slider.topPadding + slider.availableHeight / 2 - 3; width: slider.availableWidth; height: 6; radius: 3; color: "#334155"
                Rectangle { width: slider.visualPosition * parent.width; height: parent.height; radius: 3; color: "#818cf8" }
            }
            handle: Rectangle { x: slider.leftPadding + slider.visualPosition * (slider.availableWidth - width); y: slider.topPadding + slider.availableHeight / 2 - height / 2; width: 15; height: 15; radius: 8; color: slider.pressed ? "#c7d2fe" : "#f1f5f9"; border.color: "#818cf8" }
        }
    }
    RowLayout {
        Layout.fillWidth: true
        Label { text: "Điều chỉnh trực tiếp"; font.pixelSize: 18; font.bold: true; color: "#f1f5f9"; Layout.fillWidth: true }
        Mirra.ActionButton {
            objectName: "fogResetButton"
            text: "Khôi phục mặc định"
            onClicked: root.controls.command("reset_settings", {})
        }
    }
    Label { text: "Thay đổi áp dụng khi đang Preview hoặc Camera Ảo. Cấu hình tự lưu; nét vẽ chỉ giữ trong phiên."; color: "#94a3b8"; wrapMode: Text.WordWrap; Layout.fillWidth: true }
    Flow {
        Layout.fillWidth: true
        spacing: 8
        Mirra.ActionButton {
            id: fogButton
            text: "Giữ để tạo sương"; enabled: root.controls.ready
            onPressed: root.controls.command("fog_hold", {active: true})
            onReleased: root.controls.command("fog_hold", {active: false})
            onCanceled: root.controls.command("fog_hold", {active: false})
            Timer { interval: 150; running: fogButton.pressed && fogButton.enabled; repeat: true; onTriggered: root.controls.command("fog_hold", {active: true}) }
        }
        Mirra.ActionButton {
            id: undoButton
            objectName: "fogUndoButton"
            text: "Hoàn tác nét (Z)"
            enabled: root.controls.ready && !!root.controls.telemetry.canUndo
            onClicked: root.controls.command("undo", {})
            Shortcut {
                sequence: "Z"
                autoRepeat: false
                enabled: root.controls.ready && undoButton.visible
                onActivated: root.controls.command("undo", {})
            }
        }
        Mirra.ActionButton { objectName: "fogClearButton"; text: "Xoá sạch"; enabled: root.controls.ready; onClicked: root.controls.command("clear", {}) }
        Mirra.ActionButton { text: "Phủ lại sương"; enabled: root.controls.ready; onClicked: root.controls.command("refill", {}) }
        Mirra.ActionButton { objectName: "fogSaveButton"; text: "Lưu PNG"; tone: "#4f46e5"; enabled: root.controls.ready; onClicked: bridge.requestSaveFile("Ảnh PNG (*.png)", "save_png") }
    }
    GridLayout {
        columns: 2; columnSpacing: 24; rowSpacing: 12
        Layout.fillWidth: true
        Setting { settingKey: "density"; caption: "Độ dày sương" }
        Setting { settingKey: "blur"; caption: "Độ mờ"; upper: 60; increment: 1 }
        Setting { settingKey: "whiteness"; caption: "Độ trắng" }
        Setting { settingKey: "brush_radius"; caption: "Cỡ nét viết"; lower: 2; upper: 80; increment: 1 }
        Setting { settingKey: "wipe_size"; caption: "Phạm vi lau"; lower: 0.3; upper: 4; increment: 0.05 }
        Setting { settingKey: "wipe_strength"; caption: "Lực lau"; lower: 0.01 }
        Setting { settingKey: "hand_sensitivity"; caption: "Độ nhạy nhận diện ngón tay" }
        Setting { settingKey: "smoothing"; caption: "Làm mượt tay"; lower: 0.1; upper: 0.9 }
    }
    Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: "#2b3a53" }
    Label { text: "Nhận diện cử chỉ"; font.pixelSize: 16; font.bold: true; color: "#f1f5f9" }
    Label {
        text: "Mở một bàn tay để phủ sương toàn màn hình. Mở cả hai tay rồi di chuyển để lau. Duỗi ngón trỏ trong 0,1 giây để viết, nắm tay để nghỉ. Trên cửa sổ Preview (Rust Core), kéo chuột trái để viết và kéo chuột phải để lau ngay cả khi tắt cử chỉ tay."
        color: "#94a3b8"; wrapMode: Text.WordWrap; Layout.fillWidth: true; font.pixelSize: 12
    }
    component GestureSwitch: Mirra.MirrorSwitch {
        required property string settingKey
        objectName: "fog-" + settingKey
        checked: !!root.controls.values[settingKey]
        onToggled: { let patch = {}; patch[settingKey] = checked; root.controls.update(patch) }
        ToolTip.text: text + (checked ? " · Bật" : " · Tắt")
    }
    GridLayout {
        columns: 2; columnSpacing: 24; rowSpacing: 8; Layout.fillWidth: true
        GestureSwitch { text: "Một tay tạo sương"; settingKey: "auto_fog" }
        GestureSwitch { text: "Hai tay lau sương"; settingKey: "wipe_enabled" }
        GestureSwitch { text: "Viết bằng ngón trỏ"; settingKey: "draw_enabled" }
        GestureSwitch { text: "Hiện con trỏ Preview"; settingKey: "show_cursor" }
        Setting { settingKey: "fog_delay_ms"; caption: "Giữ một tay để tạo sương (ms)"; lower: 100; upper: 1000; increment: 10; precision: 0 }
        Setting { settingKey: "fog_guard_ms"; caption: "Chờ tạo sương sau khi lau (ms)"; lower: 100; upper: 1000; increment: 10; precision: 0 }
        Setting { settingKey: "wipe_delay_ms"; caption: "Giữ hai tay để lau (ms)"; lower: 30; upper: 500; increment: 10; precision: 0 }
    }
    Label {
        text: !root.controls.running ? "Bật Preview/Camera Ảo để xem chỉ báo tay."
             : "Tay: " + Number(root.controls.telemetry.hands || 0)
               + (root.controls.telemetry.fogHands === 1 ? " · Đang phủ sương" : "")
               + " · " + Number(root.controls.telemetry.fps || 0).toFixed(1) + " FPS"
        color: "#94a3b8"; wrapMode: Text.WordWrap; Layout.fillWidth: true; font.pixelSize: 12
    }
    Flow {
        Layout.fillWidth: true; spacing: 8
        Mirra.ActionButton { text: bridge.probeBusy ? "Đang dò…" : "Dò độ phân giải camera"; enabled: !bridge.running && !bridge.probeBusy; onClicked: bridge.probeFormats() }
    }
    RowLayout {
        Label { text: "Mức khác:"; color: "#94a3b8" }
        TextField { id: customSize; placeholderText: "Ví dụ: 1920x1080"; color: "#e2e8f0"; Layout.fillWidth: true; enabled: !bridge.running; background: Rectangle { radius: 8; color: "#111b2d"; border.color: "#334155" } }
        Mirra.ActionButton { text: "Chọn"; enabled: !bridge.running && !bridge.probeBusy; onClicked: bridge.setVideoSize(customSize.text) }
    }
    Label { text: "Chọn độ phân giải trước khi chạy. Camera sẽ xác nhận kích thước thực tế; không tự nâng độ phân giải."; color: "#94a3b8"; wrapMode: Text.WordWrap; Layout.fillWidth: true; font.pixelSize: 12 }
    Label { objectName: "fogConfigStatus"; text: root.controls.error || (root.controls.saving ? "Đang lưu cấu hình…" : "Cấu hình sẽ được giữ cho lần mở sau."); color: root.controls.error ? "#fbbf24" : "#64748b"; wrapMode: Text.WordWrap; Layout.fillWidth: true; font.pixelSize: 12 }
}
