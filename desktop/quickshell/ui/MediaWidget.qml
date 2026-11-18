import QtQuick
import Quickshell
import Quickshell.Services.Mpris
import Quickshell.Wayland

// The music player for Quiet and Studio, driven by whichever MPRIS player is
// active. It sits on the bottom layer, so windows cover it. Controls a player
// does not support are disabled. Studio's piano roll is a pattern seeded from
// the track title: decoration that doubles as the seek bar, not audio analysis.
Scope {
    id: media
    required property var shell
    readonly property string mono: "DejaVu Sans Mono"
    readonly property var players: Mpris.players.values
    readonly property var player: players.find(p => p.isPlaying) || (players.length > 0 ? players[0] : null)
    readonly property bool playing: player !== null && player.isPlaying
    readonly property string title: player ? (player.trackTitle || player.identity || "Unknown title") : ""
    readonly property string artist: player ? (player.trackArtist || player.identity || "") : ""
    readonly property real length: player && player.lengthSupported ? player.length : 0
    readonly property real position: player && player.positionSupported ? player.position : 0
    readonly property real fraction: length > 0 ? Math.max(0, Math.min(1, position / length)) : 0
    readonly property bool seekable: player !== null && player.canSeek && length > 0
    function clock(seconds) {
        const s = Math.max(0, Math.floor(seconds));
        return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0");
    }
    function toggle() { if (player && player.canTogglePlaying) player.togglePlaying(); }
    function next() { if (player && player.canGoNext) player.next(); }
    function previous() { if (player && player.canGoPrevious) player.previous(); }
    function seek(f) { if (seekable) player.position = Math.max(0, Math.min(1, f)) * length; }
    function state() {
        return { players: players.length, title: title, artist: artist, playing: playing, position: position, length: length, canSeek: seekable };
    }
    // A deterministic note pattern per title.
    readonly property var notes: {
        let seed = 7;
        for (let i = 0; i < title.length; i++) seed = (seed * 31 + title.charCodeAt(i)) % 2147483647;
        const rnd = () => { seed = (seed * 48271) % 2147483647; return seed / 2147483647; };
        const out = [];
        let t = 1, pitch = 4;
        while (t < 97) {
            const len = 2 + rnd() * 5;
            pitch = Math.max(0, Math.min(7, pitch + Math.round(rnd() * 4 - 2)));
            out.push({ start: t, len: Math.min(len, 99 - t), pitch: pitch });
            t += len + (rnd() < 0.25 ? 2.5 : 0.4);
        }
        return out;
    }
    // MPRIS does not push position; sample it once a second while playing.
    Timer { interval: 1000; repeat: true; running: media.playing && !Theme.classic; onTriggered: media.player.positionChanged() }

    Variants {
        model: Quickshell.screens
        delegate: PanelWindow {
            required property var modelData
            screen: modelData
            // Hidden on screens too narrow to hold it beside the Today widget.
            visible: !Theme.classic && modelData.width >= 1100
            anchors { top: true; right: true }
            // Same top and side insets as the Today widget; Quiet stays on the 40-unit grid.
            margins { top: 120; right: Theme.studio ? 72 : 120 }
            implicitWidth: Theme.studio ? 392 : 320
            implicitHeight: Theme.studio ? 300 : 200
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Bottom
            WlrLayershell.namespace: "kirios-media"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            color: "transparent"

            // ---------- Quiet: a grid card ----------
            Rectangle {
                visible: Theme.quiet
                anchors.fill: parent
                color: Theme.panel
                border.color: Theme.border
                Text { x: 12; y: 12; text: media.player ? "NOW PLAYING" : "NO PLAYER"; color: Theme.muted; font.family: media.mono; font.pixelSize: 10; font.letterSpacing: 1 }
                Text { x: 12; y: 30; width: parent.width - 24; elide: Text.ElideRight; text: media.player ? media.title : "Nothing is playing"; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.bold: true }
                Text { x: 12; y: 54; width: parent.width - 24; elide: Text.ElideRight; text: media.player ? media.artist : "Start music in any MPRIS application."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                Rectangle { y: 80; width: parent.width; height: 1; color: Theme.border; opacity: 0.15 }
                Item {
                    y: 81; width: parent.width; height: 78
                    opacity: media.player ? 1 : 0.4
                    Rectangle {
                        x: 12; y: 24; width: parent.width - 24; height: 8; color: Theme.highlight
                        Rectangle { width: parent.width * media.fraction; height: 8; color: Theme.text }
                        MouseArea { anchors.fill: parent; anchors.margins: -8; enabled: media.seekable; onClicked: mouse => media.seek((mouse.x - 8) / (width - 16)) }
                    }
                    Text { x: 12; y: 44; text: media.clock(media.position); color: Theme.muted; font.family: media.mono; font.pixelSize: 11 }
                    Text { anchors { right: parent.right; rightMargin: 12 } y: 44; text: media.length > 0 ? media.clock(media.length) : "–:––"; color: Theme.muted; font.family: media.mono; font.pixelSize: 11 }
                }
                Rectangle { y: 159; width: parent.width; height: 1; color: Theme.border }
                Row {
                    y: 160
                    Repeater {
                        model: [
                            { glyph: "prev", action: "previous" },
                            { glyph: "play", action: "toggle" },
                            { glyph: "next", action: "next" }
                        ]
                        delegate: Rectangle {
                            id: qbtn
                            required property var modelData
                            readonly property bool able: media.player !== null && (modelData.action === "toggle" ? media.player.canTogglePlaying : modelData.action === "next" ? media.player.canGoNext : media.player.canGoPrevious)
                            width: 320 / 3; height: 40
                            color: qbtnArea.containsMouse && able ? Theme.text : "transparent"
                            opacity: able ? 1 : 0.35
                            Rectangle { visible: qbtn.modelData.action !== "previous"; width: 1; height: parent.height; color: Theme.border; opacity: 0.15 }
                            Glyph { anchors.centerIn: parent; size: 16; filled: true; name: qbtn.modelData.action === "toggle" && media.playing ? "pause" : qbtn.modelData.glyph; color: qbtnArea.containsMouse && qbtn.able ? Theme.panel : Theme.text }
                            MouseArea { id: qbtnArea; anchors.fill: parent; hoverEnabled: true; enabled: qbtn.able; onClicked: media[qbtn.modelData.action]() }
                        }
                    }
                }
            }

            // ---------- Studio: cover, piano-roll seek bar, round transport ----------
            Rectangle {
                id: card
                visible: Theme.studio
                anchors.fill: parent
                radius: 22
                color: Qt.alpha(Theme.panel, 0.94)
                border.color: Theme.border
                Rectangle {
                    x: 16; y: 16; width: 84; height: 84; radius: 14
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: Theme.accent }
                        GradientStop { position: 1; color: Theme.signature }
                    }
                    border.width: media.playing ? 2 : 0
                    border.color: Theme.accent
                    Rectangle { anchors.centerIn: parent; width: 32; height: 32; radius: 16; color: Theme.background; border.width: 2; border.color: Theme.text }
                }
                Text { x: 114; y: 24; text: media.player ? "NOW PLAYING" : "NO PLAYER"; color: Theme.muted; font.family: media.mono; font.pixelSize: 10; font.letterSpacing: 1 }
                Text { x: 114; y: 42; width: parent.width - 130; elide: Text.ElideRight; text: media.player ? media.title : "Nothing is playing"; color: Theme.text; font.family: Theme.font; font.pixelSize: 19; font.bold: true }
                Text { x: 114; y: 70; width: parent.width - 130; elide: Text.ElideRight; text: media.player ? media.artist : "Start music in any MPRIS application."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                Rectangle {
                    id: roll
                    x: 16; y: 114; width: parent.width - 32; height: 92; radius: 8
                    clip: true
                    color: Theme.background
                    border.color: Theme.border
                    opacity: media.player ? 1 : 0.4
                    Repeater {
                        model: 8
                        delegate: Rectangle { required property int index; x: roll.width / 8 * index; width: 1; height: roll.height; color: Theme.border; opacity: 0.5 }
                    }
                    Rectangle { width: roll.width * media.fraction; height: roll.height; color: Qt.alpha(Theme.accent, 0.08) }
                    Repeater {
                        model: media.player ? media.notes : []
                        delegate: Rectangle {
                            required property var modelData
                            readonly property real at: media.fraction * 100
                            x: roll.width * modelData.start / 100
                            y: 6 + modelData.pitch * 10.5
                            width: roll.width * modelData.len / 100; height: 9; radius: 3
                            color: at >= modelData.start + modelData.len ? Theme.accent : at >= modelData.start ? Theme.signature : Theme.border
                            Behavior on color { ColorAnimation { duration: Theme.motionMs > 0 ? 200 : 0 } }
                        }
                    }
                    Rectangle { x: roll.width * media.fraction - 1; width: 2; height: roll.height; color: Theme.signature; visible: media.player !== null }
                    MouseArea { anchors.fill: parent; enabled: media.seekable; onClicked: mouse => media.seek(mouse.x / width) }
                }
                Text { x: 16; y: 211; text: media.clock(media.position); color: Theme.muted; font.family: media.mono; font.pixelSize: 11 }
                Text { anchors { right: parent.right; rightMargin: 16 } y: 211; text: media.length > 0 ? media.clock(media.length) : "–:––"; color: Theme.muted; font.family: media.mono; font.pixelSize: 11 }
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: 232
                    spacing: 12
                    Repeater {
                        model: [
                            { glyph: "prev", action: "previous", size: 38 },
                            { glyph: "play", action: "toggle", size: 52 },
                            { glyph: "next", action: "next", size: 38 }
                        ]
                        delegate: Item {
                            id: sbtn
                            required property var modelData
                            readonly property bool able: media.player !== null && (modelData.action === "toggle" ? media.player.canTogglePlaying : modelData.action === "next" ? media.player.canGoNext : media.player.canGoPrevious)
                            width: modelData.size; height: 52
                            opacity: able ? 1 : 0.35
                            Rectangle {
                                anchors.centerIn: parent
                                width: sbtn.modelData.size; height: sbtn.modelData.size; radius: width / 2
                                color: sbtn.modelData.action === "toggle" ? Theme.accent : Theme.surface
                                scale: sbtnArea.pressed ? 0.93 : sbtnArea.containsMouse && sbtn.able ? 1.12 : 1
                                Behavior on scale { NumberAnimation { duration: Theme.motionMs > 0 ? 200 : 0; easing.type: Easing.OutBack } }
                                Glyph { anchors.centerIn: parent; size: sbtn.modelData.action === "toggle" ? 20 : 15; filled: true; name: sbtn.modelData.action === "toggle" && media.playing ? "pause" : sbtn.modelData.glyph; color: sbtn.modelData.action === "toggle" ? Theme.background : Theme.text }
                            }
                            MouseArea { id: sbtnArea; anchors.fill: parent; hoverEnabled: true; enabled: sbtn.able; onClicked: media[sbtn.modelData.action]() }
                        }
                    }
                }
            }
        }
    }
}
