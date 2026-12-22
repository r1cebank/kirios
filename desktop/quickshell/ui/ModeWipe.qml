import QtQuick
import Quickshell
import Quickshell.Wayland

// Covers the screen while the experience changes underneath. Into Studio: a
// diagonal teal band with a magenta leading edge. Into Quiet: a short shutter.
// The surface exists only while a transition runs and never takes input.
PanelWindow {
    id: wipe
    property string target: ""
    property bool running: false
    readonly property var studio: Theme.tokens.experiences.studio
    readonly property var quiet: Theme.tokens.experiences.quiet
    function play(name) {
        sweep.stop();
        shutter.stop();
        target = name;
        running = true;
        if (name === "studio") sweep.restart();
        else shutter.restart();
    }
    function cancel() {
        sweep.stop();
        shutter.stop();
        running = false;
    }
    visible: running
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    mask: Region {}
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kirios-wipe"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    color: "transparent"

    Item {
        id: area
        anchors.fill: parent
        clip: true
        Item {
            id: band
            visible: wipe.target === "studio"
            width: area.width * 1.7
            height: area.height * 1.4
            y: -area.height * 0.2
            x: -width * 1.2
            // Shear the band so its edges lean, like the mock's sweep.
            transform: Matrix4x4 { matrix: Qt.matrix4x4(1, -0.32, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1) }
            Rectangle { anchors.fill: parent; color: wipe.studio.accents.teal }
            Rectangle { width: 20; height: parent.height; color: wipe.studio.background }
            Rectangle { anchors.right: parent.right; width: 56; height: parent.height; color: wipe.studio.signature }
        }
        Rectangle {
            id: shade
            visible: wipe.target !== "studio"
            anchors.fill: parent
            color: wipe.quiet.background
            opacity: 0
        }
    }
    SequentialAnimation {
        id: sweep
        NumberAnimation { target: band; property: "x"; from: -band.width * 1.2; to: -area.width * 0.2; duration: 310; easing.type: Easing.InOutCubic }
        ScriptAction { script: Experience.set(wipe.target) }
        PauseAnimation { duration: 120 }
        NumberAnimation { target: band; property: "x"; to: area.width * 1.5; duration: 310; easing.type: Easing.InOutCubic }
        ScriptAction { script: wipe.running = false }
    }
    SequentialAnimation {
        id: shutter
        NumberAnimation { target: shade; property: "opacity"; from: 0; to: 1; duration: 110 }
        ScriptAction { script: Experience.set(wipe.target) }
        PauseAnimation { duration: 40 }
        NumberAnimation { target: shade; property: "opacity"; to: 0; duration: 110 }
        ScriptAction { script: wipe.running = false }
    }
}
