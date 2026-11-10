import QtQuick
import QtQuick.Controls

Button {
    id: control
    implicitHeight: 36
    implicitWidth: label.implicitWidth + 28
    hoverEnabled: true
    font.family: "DejaVu Sans"
    font.pixelSize: 13
    Accessible.name: text
    contentItem: Text {
        id: label
        text: control.text
        font: control.font
        color: control.down ? "#1e1e2e" : "#cdd6f4"
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
    background: Rectangle {
        radius: 8
        color: control.down ? "#89b4fa" : control.hovered ? "#313244" : "#232334"
        border.width: control.activeFocus ? 2 : 1
        border.color: control.activeFocus ? "#89b4fa" : "#45475a"
    }
}
