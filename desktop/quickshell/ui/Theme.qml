pragma Singleton
import QtQuick
import Quickshell.Io

QtObject {
    readonly property var tokens: JSON.parse(tokensFile.text())
    readonly property color background: tokens.background
    readonly property color panel: tokens.panel
    readonly property color surface: tokens.surface
    readonly property color highlight: tokens.highlight
    readonly property color border: tokens.border
    readonly property color text: tokens.text
    readonly property color muted: tokens.muted
    readonly property color accent: tokens.accents[Preferences.value.accent]
    readonly property string font: tokens.font
    readonly property int radius: tokens.radius
    readonly property int spacing: tokens.spacing
    readonly property FileView tokensFile: FileView {
        path: Qt.resolvedUrl("tokens.json")
        blockLoading: true
    }
}
