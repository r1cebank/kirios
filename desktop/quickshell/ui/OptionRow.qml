import QtQuick
import QtQuick.Layouts

// One classic setting: every choice is a named button and the current one is filled.
RowLayout {
    id: row
    property string label
    property var values: []
    property var current
    property bool locked: false
    signal chosen(var value)
    Layout.fillWidth: true
    spacing: 8
    Text { text: row.label; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
    Item { Layout.fillWidth: true }
    Repeater {
        model: row.values
        delegate: ShellButton {
            required property var modelData
            Layout.preferredWidth: 96
            text: Preferences.label(modelData)
            selected: row.current === modelData
            enabled: !row.locked
            Accessible.name: row.label + ": " + text + (selected ? ", selected" : "")
            onClicked: if (!selected) row.chosen(modelData)
        }
    }
}
