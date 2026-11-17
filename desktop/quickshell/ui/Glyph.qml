import QtQuick
import QtQuick.Shapes

// Line glyphs drawn from path data, so no icon theme or font is required.
Item {
    id: glyph
    property string name: "app"
    property color color: Theme.text
    property real size: 20
    readonly property var paths: ({
        app: "M5 5h14v14H5z",
        term: "M3 5h18v14H3zM7 10l3 2.5L7 15M12.5 15H17",
        folder: "M3 6h6l2 2h10v11H3z",
        globe: "M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18",
        grid: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z",
        lock: "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3",
        sliders: "M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4"
    })
    implicitWidth: size
    implicitHeight: size
    Shape {
        anchors.centerIn: parent
        width: 24
        height: 24
        scale: glyph.size / 24
        ShapePath {
            strokeColor: glyph.color
            strokeWidth: 1.7
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: glyph.paths[glyph.name] || glyph.paths.app }
        }
    }
}
