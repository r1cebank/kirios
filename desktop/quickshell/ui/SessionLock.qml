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
                // Opaque from the first frame: only the drawing fades in, never
                // the surface, so nothing behind the lock is ever visible.
                color: Theme.background

                Item {
                    id: stage
                    anchors.fill: parent
                    // The entrance timeline from the v2 mock (`.lock.anim`):
                    // everything fades in over 350 ms; Studio's tails fall,
                    // the headband draws, the ear pads pop and the tie drops,
                    // and the time and date fade in from 300 ms. Reduced
                    // motion and classic start at the final frame. So does a
                    // lock restored after a crash: it appears before the saved
                    // experience is read, so these must not be bindings that
                    // would blank it again when the experience arrives.
                    property real fade: 1
                    property real mid: 1
                    property real tails: 1
                    property real band: 1
                    property real pads: 1
                    property real tie: 1
                    property real shake: 0
                    opacity: fade
                    Component.onCompleted: {
                        if (Theme.motionMs === 0) return;
                        // One by one: the QML engine rejects a chained assignment here.
                        stage.fade = 0;
                        stage.mid = 0;
                        stage.tails = 0;
                        stage.band = 0;
                        stage.pads = 0;
                        stage.tie = 0;
                        entrance.start();
                    }

                    ParallelAnimation {
                        id: entrance
                        NumberAnimation { target: stage; property: "fade"; to: 1; duration: 350; easing.type: Easing.BezierSpline; easing.bezierCurve: [0, 0, 0.58, 1, 1, 1] }
                        SequentialAnimation {
                            PauseAnimation { duration: 300 }
                            NumberAnimation { target: stage; property: "mid"; to: 1; duration: 500; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.25, 0.1, 0.25, 1, 1, 1] }
                        }
                        NumberAnimation { target: stage; property: "tails"; to: 1; duration: 800; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0.8, 0.2, 1, 1, 1] }
                        SequentialAnimation {
                            PauseAnimation { duration: 150 }
                            NumberAnimation { target: stage; property: "band"; to: 1; duration: 800; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.3, 0, 0.2, 1, 1, 1] }
                        }
                        SequentialAnimation {
                            PauseAnimation { duration: 450 }
                            NumberAnimation { target: stage; property: "pads"; to: 1; duration: 500; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0.9, 0.25, 1.12, 1, 1] }
                        }
                        SequentialAnimation {
                            PauseAnimation { duration: 500 }
                            NumberAnimation { target: stage; property: "tie"; to: 1; duration: 600; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0.9, 0.25, 1.12, 1, 1] }
                        }
                    }
                    // Studio's failure pill shakes once, as in the mock.
                    SequentialAnimation {
                        id: shaking
                        NumberAnimation { target: stage; property: "shake"; to: -10; duration: 80 }
                        NumberAnimation { target: stage; property: "shake"; to: 9; duration: 80 }
                        NumberAnimation { target: stage; property: "shake"; to: -6; duration: 80 }
                        NumberAnimation { target: stage; property: "shake"; to: 4; duration: 80 }
                        NumberAnimation { target: stage; property: "shake"; to: 0; duration: 80 }
                    }
                    Connections {
                        target: lock
                        function onFailureChanged() { if (lock.failure.length > 0 && Theme.studio && Theme.motionMs > 0) shaking.restart(); }
                    }

                    // No pointer on the lock; it accepts the keyboard only.
                    MouseArea { anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.NoButton; cursorShape: Qt.BlankCursor }

                    // ---------- Studio ----------
                    Image {
                        visible: Theme.studio
                        anchors.fill: parent
                        source: "assets/lock-studio-ground.svg"
                        sourceSize: Qt.size(1280, 800)
                        fillMode: Image.PreserveAspectCrop
                    }
                    Item {
                        visible: Theme.studio
                        width: 1280; height: 800
                        anchors.centerIn: parent
                        scale: Math.min(stage.width / 1280, stage.height / 800)

                        Image {
                            anchors.fill: parent
                            source: "assets/lock-studio-tails.svg"
                            sourceSize: Qt.size(1280, 800)
                            opacity: stage.tails
                            transform: Translate { y: -90 * (1 - stage.tails) }
                        }
                        Image {
                            anchors.fill: parent
                            source: "assets/lock-studio-face.svg"
                            sourceSize: Qt.size(1280, 800)
                        }
                        // The headband draws from the left ear to the right.
                        Canvas {
                            id: band
                            x: 424; y: 112; width: 432; height: 168
                            readonly property real progress: stage.band
                            onProgressChanged: requestPaint()
                            onPaint: {
                                const ctx = getContext("2d");
                                ctx.reset();
                                if (progress <= 0) return;
                                const start = -160.1 * Math.PI / 180;
                                ctx.strokeStyle = "#39c5bb";
                                ctx.lineWidth = 12;
                                ctx.lineCap = "round";
                                ctx.beginPath();
                                ctx.arc(640 - x, 340 - y, 215, start, start + 140.2 * Math.PI / 180 * progress, false);
                                ctx.stroke();
                            }
                        }
                        Repeater {
                            model: [399, 829]
                            delegate: Image {
                                required property int modelData
                                x: modelData; y: 281; width: 52; height: 118
                                source: "assets/lock-studio-pad.svg"
                                sourceSize: Qt.size(52, 118)
                                opacity: stage.pads
                                scale: 0.3 + 0.7 * stage.pads
                            }
                        }
                        Image {
                            x: 610; y: 565; width: 60; height: 132
                            source: "assets/lock-studio-tie.svg"
                            sourceSize: Qt.size(60, 132)
                            opacity: stage.tie
                            transform: Translate { y: -40 * (1 - stage.tie) }
                        }
                        Text { x: 366; y: 600; text: "01"; color: "transparent"; style: Text.Outline; styleColor: Qt.alpha(Theme.signature, 0.5); font.family: Theme.font; font.pixelSize: 104; font.bold: true }

                        Text { x: 22; y: 18; text: "KiriOS"; color: Theme.accent; font.family: Theme.font; font.pixelSize: 14; font.bold: true }
                        Text { x: 86; y: 18; text: "Locked"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14; font.bold: true }
                        Rectangle {
                            visible: lock.track.length > 0
                            anchors { right: parent.right; rightMargin: 20 }
                            y: 12; height: 32; radius: 16; width: Math.min(360, trackText.implicitWidth + 28)
                            color: Qt.alpha(Theme.panel, 0.92); border.color: Theme.border
                            Text { id: trackText; anchors.centerIn: parent; width: parent.width - 28; elide: Text.ElideRight; horizontalAlignment: Text.AlignHCenter; text: lock.track; color: Theme.text; font.family: Theme.font; font.pixelSize: 12 }
                        }

                        Item {
                            anchors.fill: parent
                            opacity: stage.mid
                            // The colon is two hair clips.
                            Row {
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
                            Row {
                                anchors.horizontalCenter: parent.horizontalCenter
                                y: 408
                                Text { text: Qt.formatDateTime(clock.date, "dddd"); color: Theme.signature; font.family: Theme.font; font.pixelSize: 17; font.bold: true }
                                Text { text: "  ·  " + Qt.formatDateTime(clock.date, "d MMMM"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 17; font.bold: true }
                            }
                            Rectangle {
                                visible: lock.failure.length > 0
                                x: (parent.width - width) / 2 + stage.shake
                                y: 444; height: 32; radius: 16; width: failText.implicitWidth + 32
                                color: Theme.signature
                                Text { id: failText; anchors.centerIn: parent; text: lock.failure; color: Theme.background; font.family: Theme.font; font.pixelSize: 13; font.bold: true }
                            }
                        }

                        // The password field carries the mock unlock button's ring.
                        Rectangle {
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: 716; width: 352; height: 58; radius: 29
                            color: Qt.alpha(Theme.accent, 0.33)
                            Rectangle { anchors { fill: parent; margins: 2 } radius: 27; color: Theme.background }
                        }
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
                            Rectangle { x: 160; width: 1; height: 40; color: Theme.border; opacity: 0.15 }
                            Rectangle { visible: lock.track.length > 0; anchors.right: parent.right; anchors.rightMargin: quietTrack.implicitWidth + 24; width: 1; height: 40; color: Theme.border; opacity: 0.15 }
                            Text { id: quietTrack; anchors { right: parent.right; rightMargin: 12 } height: 40; verticalAlignment: Text.AlignVCenter; text: lock.track; color: Theme.text; font.family: Theme.font; font.pixelSize: 12 }
                            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
                        }
                        Item {
                            anchors.fill: parent
                            opacity: stage.mid
                            // 240-unit light time; the colon is two ink squares.
                            Row {
                                x: 120; y: 141
                                spacing: 22
                                Text { text: Qt.formatDateTime(clock.date, "hh"); color: Theme.text; font.family: Theme.font; font.pixelSize: 240; font.weight: Font.Light; font.letterSpacing: -9.6 }
                                Column {
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 44
                                    Repeater {
                                        model: 2
                                        delegate: Rectangle { width: 22; height: 22; color: Theme.text }
                                    }
                                }
                                Text { text: Qt.formatDateTime(clock.date, "mm"); color: Theme.text; font.family: Theme.font; font.pixelSize: 240; font.weight: Font.Light; font.letterSpacing: -9.6 }
                            }
                            Text { x: 120; y: 400; height: 40; verticalAlignment: Text.AlignVCenter; text: Qt.formatDateTime(clock.date, "dddd d MMMM").toUpperCase(); color: Theme.muted; font.family: lock.mono; font.pixelSize: 13; font.letterSpacing: 1.3 }
                            Rectangle {
                                visible: lock.failure.length > 0
                                x: 120; y: 480; width: 480; height: 40
                                color: Theme.text
                                Text { x: 12; height: 40; verticalAlignment: Text.AlignVCenter; text: lock.failure; color: Theme.panel; font.family: Theme.font; font.pixelSize: 13; font.bold: true }
                            }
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
