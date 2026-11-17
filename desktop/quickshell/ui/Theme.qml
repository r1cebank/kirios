pragma Singleton
import QtQuick
import Quickshell.Io

QtObject {
    readonly property var tokens: JSON.parse(tokensFile.text())
    // "classic" is the unchanged development style; Quiet and Studio overlay
    // their own palette, radius and motion budget from the same token file.
    readonly property bool classic: Experience.name === "classic"
    readonly property bool quiet: Experience.name === "quiet"
    readonly property bool studio: Experience.name === "studio"
    readonly property var palette: classic ? tokens : tokens.experiences[Experience.name]
    readonly property bool accentFixed: !classic && palette.fixedAccent !== undefined
    readonly property color background: palette.background
    readonly property color panel: palette.panel
    readonly property color surface: palette.surface
    readonly property color highlight: palette.highlight
    readonly property color border: palette.border
    readonly property color text: palette.text
    readonly property color muted: palette.muted
    readonly property color accent: palette.accents[accentFixed ? palette.fixedAccent : Preferences.value.accent]
    readonly property color signature: palette.signature !== undefined ? palette.signature : accent
    readonly property string font: tokens.font
    readonly property int radius: palette.radius
    readonly property int controlRadius: classic ? 8 : quiet ? 0 : 14
    readonly property int spacing: tokens.spacing
    // 0 means immediate state changes: classic, reduced motion, or no budget.
    readonly property int motionMs: classic || Experience.reducedMotion ? 0 : palette.motionMs
    readonly property FileView tokensFile: FileView {
        path: Qt.resolvedUrl("tokens.json")
        blockLoading: true
    }
}
