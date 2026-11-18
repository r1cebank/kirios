import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Pam
import Quickshell.Wayland

// The session lock for Quiet and Studio (ADR 0024). The compositor holds the
// lock; this draws it and releases it only when PAM reports success. A marker
// written by the lock helper lets a restarted shell take a held lock back.
Scope {
    id: lock
    required property var shell
    readonly property string mono: "DejaVu Sans Mono"
    readonly property string markerPath: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/kirios-session-locked"
    // Read synchronously at start so a restored lock precedes any other surface.
    property bool engaged: marker.text().trim() === "locked"
    property bool checking: false
    property string failure: ""
    property string pending: ""
    readonly property bool secure: sessionLock.secure
    readonly property string track: shell.mediaTitle

    readonly property FileView marker: FileView {
        path: lock.markerPath
        blockLoading: true
        printErrors: false
    }

    // The helper offers the lock to the shell; classic declines so Hyprlock draws.
    function engage() {
        if (engaged) return true;
        if (Theme.classic) return false;
        failure = "";
        engaged = true;
        return true;
    }
    function submit(password) {
        if (checking || password.length === 0) return;
        failure = "";
        pending = password;
        checking = true;
        if (!pam.start()) {
            pending = "";
            checking = false;
            failure = "Authentication could not start. Use Ctrl+Alt+F2 to recover.";
        }
    }
    function release() {
        engaged = false;
        failure = "";
        // Fixed argument vector; the path is derived from the runtime directory.
        Quickshell.execDetached(["rm", "-f", markerPath]);
    }
    function state() { return { engaged: engaged, secure: secure, checking: checking, failed: failure.length > 0 }; }

    PamContext {
        id: pam
        config: "kirios-lock"
        onPamMessage: {
            if (responseRequired) {
                respond(lock.pending);
                lock.pending = "";
            }
        }
        onCompleted: result => {
            lock.pending = "";
            lock.checking = false;
            if (result === PamResult.Success) lock.release();
            else lock.failure = "Authentication failed. Try again.";
        }
    }

    SystemClock { id: clock; precision: SystemClock.Minutes }

    WlSessionLock {
        id: sessionLock
        locked: lock.engaged
        surface: Component {
            WlSessionLockSurface {
                id: surface
                color: Theme.background

                Item {
                    id: stage
                    anchors.fill: parent
                    property bool shown: false
                    Component.onCompleted: shown = true
                    // No pointer on the lock; it accepts the keyboard only.
                    MouseArea { anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.NoButton; cursorShape: Qt.BlankCursor }

                    // ---------- Studio ----------
                    Item {
                        visible: Theme.studio
                        width: 1280; height: 800
                        anchors.centerIn: parent
                        scale: Math.min(stage.width / 1280, stage.height / 800)
                        Image {
                            anchors.fill: parent
                            source: "assets/lock-studio.svg"
                            sourceSize: Qt.size(1280, 800)
                            opacity: stage.shown ? 1 : 0
                            // The artwork settles into place once when the lock appears.
                            transform: Translate {
                                y: stage.shown ? 0 : -60
                                Behavior on y { NumberAnimation { duration: Theme.motionMs * 2; easing.type: Easing.OutCubic } }
                            }
                            Behavior on opacity { NumberAnimation { duration: Theme.motionMs * 2 } }
                        }
                        Text { x: 22; y: 18; text: "KiriOS"; color: Theme.accent; font.family: Theme.font; font.pixelSize: 14; font.bold: true }
                        Text { x: 86; y: 18; text: "Locked"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14; font.bold: true }
                        Rectangle {
                            visible: lock.track.length > 0
                            anchors { right: parent.right; rightMargin: 20 }
                            y: 12; height: 32; radius: 16; width: Math.min(360, trackText.implicitWidth + 28)
                            color: Qt.alpha(Theme.panel, 0.92); border.color: Theme.border
                            Text { id: trackText; anchors.centerIn: parent; width: parent.width - 28; elide: Text.ElideRight; horizontalAlignment: Text.AlignHCenter; text: lock.track; color: Theme.text; font.family: Theme.font; font.pixelSize: 12 }
                        }
                        // The colon is two hair clips.
                        Row {
                            id: time
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: 262
                            spacing: 14
                            Text { text: Qt.formatDateTime(clock.date, "hh"); color: Theme.text; font.family: Theme.font; font.pixelSize: 124; font.bold: true }
                            Column {
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 26
                                Repeater {
                                    model: 2
                                    delegate: Rectangle { width: 20; height: 20; radius: 5; color: Theme.background; border.width: 4; border.color: Theme.signature }
                                }
                            }
                            Text { text: Qt.formatDateTime(clock.date, "mm"); color: Theme.text; font.family: Theme.font; font.pixelSize: 124; font.bold: true }
                        }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; y: 408; text: Qt.formatDateTime(clock.date, "dddd  ·  d MMMM"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 17; font.bold: true }
                        Rectangle {
                            visible: lock.failure.length > 0
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: 444; height: 32; radius: 16; width: failText.implicitWidth + 32
                            color: Theme.signature
                            Text { id: failText; anchors.centerIn: parent; text: lock.failure; color: Theme.background; font.family: Theme.font; font.pixelSize: 13; font.bold: true }
                        }
                        Text { x: 366; y: 600; text: "01"; color: "transparent"; style: Text.Outline; styleColor: Qt.alpha(Theme.signature, 0.5); font.family: Theme.font; font.pixelSize: 104; font.bold: true }
                        Rectangle {
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: 722; width: 340; height: 46; radius: 23
                            color: Theme.panel
                            border.width: 2
                            border.color: lock.checking ? Theme.signature : Theme.accent
                            TextInput {
                                id: studioField
                                anchors { fill: parent; leftMargin: 22; rightMargin: 22 }
                                verticalAlignment: TextInput.AlignVCenter
                                horizontalAlignment: TextInput.AlignHCenter
                                echoMode: TextInput.Password
                                enabled: !lock.checking
                                focus: Theme.studio
                                color: Theme.text
                                font.family: Theme.font; font.pixelSize: 16
                                Accessible.name: "Password"
                                onAccepted: { lock.submit(text); text = ""; }
                                Text { anchors.centerIn: parent; visible: studioField.text.length === 0; text: lock.checking ? "Checking…" : "Password, then Enter"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                            }
                        }
                    }

                    // ---------- Quiet, and the classic palette for a restored lock ----------
                    Item {
                        visible: !Theme.studio
                        anchors.fill: parent
                        Canvas {
                            anchors.fill: parent
                            visible: Theme.quiet
                            onPaint: {
                                const ctx = getContext("2d");
                                ctx.reset();
                                ctx.strokeStyle = Qt.rgba(0.08, 0.11, 0.14, 0.12);
                                ctx.lineWidth = 1;
                                ctx.beginPath();
                                for (let x = 0.5; x < width; x += 40) { ctx.moveTo(x, 0); ctx.lineTo(x, height); }
                                for (let y = 0.5; y < height; y += 40) { ctx.moveTo(0, y); ctx.lineTo(width, y); }
                                ctx.stroke();
                            }
                        }
                        Rectangle {
                            width: parent.width; height: 40; color: Theme.panel
                            Text { x: 12; height: 40; verticalAlignment: Text.AlignVCenter; text: "KIRIOS"; color: Theme.text; font.family: lock.mono; font.pixelSize: 12; font.letterSpacing: 1 }
                            Rectangle { x: 80; width: 1; height: 40; color: Theme.border; opacity: 0.15 }
                            Text { x: 92; height: 40; verticalAlignment: Text.AlignVCenter; text: "LOCKED"; color: Theme.text; font.family: lock.mono; font.pixelSize: 12; font.letterSpacing: 1 }
                            Text { anchors { right: parent.right; rightMargin: 12 } height: 40; verticalAlignment: Text.AlignVCenter; text: lock.track; color: Theme.text; font.family: Theme.font; font.pixelSize: 12 }
                            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
                        }
                        Text { x: 120; y: 150; text: Qt.formatDateTime(clock.date, "hh:mm"); color: Theme.text; font.family: Theme.font; font.pixelSize: 220; font.weight: Font.Light }
                        Text { x: 124; y: 420; text: Qt.formatDateTime(clock.date, "dddd d MMMM").toUpperCase(); color: Theme.muted; font.family: lock.mono; font.pixelSize: 13; font.letterSpacing: 1.3 }
                        Rectangle {
                            visible: lock.failure.length > 0
                            x: 120; y: 520; width: 480; height: 40
                            color: Theme.text
                            Text { x: 12; height: 40; verticalAlignment: Text.AlignVCenter; text: lock.failure; color: Theme.panel; font.family: Theme.font; font.pixelSize: 13; font.bold: true }
                        }
                        Rectangle {
                            x: 120; y: 600; width: 480; height: 40
                            color: Theme.panel
                            border.color: Theme.border
                            radius: Theme.classic ? Theme.radius : 0
                            TextInput {
                                id: quietField
                                anchors { fill: parent; leftMargin: 12; rightMargin: 12 }
                                verticalAlignment: TextInput.AlignVCenter
                                echoMode: TextInput.Password
                                enabled: !lock.checking
                                focus: !Theme.studio
                                color: Theme.text
                                font.family: Theme.font; font.pixelSize: 15
                                Accessible.name: "Password"
                                onAccepted: { lock.submit(text); text = ""; }
                                Text { height: parent.height; verticalAlignment: Text.AlignVCenter; visible: quietField.text.length === 0; text: lock.checking ? "Checking…" : "Password, then Enter"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                            }
                        }
                    }
                }
            }
        }
    }
}
