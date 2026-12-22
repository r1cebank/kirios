import QtQuick
import QtQuick.Controls

Button {
    id: control
    // The current choice in a group is filled with the accent.
    property bool selected: false
    implicitHeight: 36
    implicitWidth: label.implicitWidth + 28
    hoverEnabled: true
    font.family: Theme.font
    font.pixelSize: 13
    Accessible.name: text
    contentItem: Text {
        id: label
        text: control.text
        font: control.font
        color: control.down || control.selected ? Theme.background : Theme.text
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
    background: Rectangle {
        radius: Theme.controlRadius
        color: control.down || control.selected ? Theme.accent : control.hovered ? Theme.highlight : Theme.surface
        border.width: control.activeFocus ? 2 : 1
        border.color: control.activeFocus ? Theme.accent : Theme.border
    }
}
