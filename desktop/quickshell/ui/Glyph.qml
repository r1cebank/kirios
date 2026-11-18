import QtQuick
import QtQuick.Shapes

// Line glyphs drawn from path data, so no icon theme or font is required.
Item {
    id: glyph
    property string name: "app"
    property color color: Theme.text
    property real size: 20
    // Transport glyphs are solid shapes; everything else is a line drawing.
    property bool filled: false
    readonly property var paths: ({
        app: "M5 5h14v14H5z",
        term: "M3 5h18v14H3zM7 10l3 2.5L7 15M12.5 15H17",
        folder: "M3 6h6l2 2h10v11H3z",
        globe: "M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18",
        grid: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z",
        lock: "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3",
        sliders: "M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4",
        code: "M8 7l-5 5 5 5M16 7l5 5-5 5M13.5 5l-3 14",
        wave: "M3 12h1M7 8v8M11 4v16M15 9v6M19 11v2",
        cube: "M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9",
        doc: "M6 3h9l4 4v14H6zM14 3v5h5M9 12h7M9 16h7",
        bell: "M6 16v-5a6 6 0 0 1 12 0v5l2 2H4zM10 20a2 2 0 0 0 4 0",
        close: "M6 6l12 12M18 6L6 18",
        play: "M7 4l13 8-13 8z",
        pause: "M7 4h3.5v16H7zM13.5 4H17v16h-3.5z",
        next: "M5 4l10 8-10 8zM17 4h2.5v16H17z",
        prev: "M19 4L9 12l10 8zM4.5 4H7v16H4.5z"
    })
    implicitWidth: size
    implicitHeight: size
    // Observed in the VM: a Shape whose only change is its stroke colour kept
    // drawing the old colour until something else moved. Rebuilding the small
    // shape on a colour, name or fill change makes the result deterministic.
    onColorChanged: holder.rebuild()
    onNameChanged: holder.rebuild()
    onFilledChanged: holder.rebuild()
    Loader {
        id: holder
        anchors.centerIn: parent
        sourceComponent: drawing
        function rebuild() { active = false; active = true; }
    }
    Component {
        id: drawing
        Shape {
            width: 24
            height: 24
            scale: glyph.size / 24
            ShapePath {
                strokeColor: glyph.filled ? "transparent" : glyph.color
                strokeWidth: glyph.filled ? 0 : 1.7
                fillColor: glyph.filled ? glyph.color : "transparent"
                capStyle: ShapePath.RoundCap
                joinStyle: ShapePath.RoundJoin
                PathSvg { path: glyph.paths[glyph.name] || glyph.paths.app }
            }
        }
    }
}
