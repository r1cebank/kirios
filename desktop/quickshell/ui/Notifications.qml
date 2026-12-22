import QtQuick
import Quickshell
import Quickshell.Services.Notifications
import Quickshell.Wayland

// Kiri Shell owns the desktop notification service. Received notifications are
// kept as history until dismissed. Quiet lists them as plain rows; Studio
// places them as notes on source tracks over the last hour.
Scope {
    id: center
    required property var shell
    readonly property string mono: "DejaVu Sans Mono"
    readonly property var items: server.trackedNotifications.values.slice().reverse()
    readonly property int count: items.length
    property var times: ({})
    property var latest: null
    property bool toastWanted: false
    property bool toastShown: false
    property int selectedId: -1
    property double now: Date.now()
    readonly property var selectedItem: items.find(n => n.id === selectedId) || (items.length > 0 ? items[0] : null)
    readonly property var sources: items.map(n => n.appName || "Unknown").filter((v, i, a) => a.indexOf(v) === i)
    function age(n) { return Math.max(0, Math.min(60, (now - (times[n.id] || now)) / 60000)); }
    function ageText(n) { const m = Math.floor(age(n)); return m < 1 ? "now" : m + " min ago"; }
    function tone(source) {
        const a = Theme.palette.accents;
        return [Theme.accent, Theme.signature, a.amber, a.blue][Math.max(0, sources.indexOf(source)) % 4];
    }
    function dismissSelected() { if (selectedItem) selectedItem.dismiss(); }
    function clear() { items.forEach(n => n.dismiss()); }
    function state() {
        return { count: count, open: shell.notificationsOpen, toast: toastWanted, items: items.map(n => ({ app: n.appName, summary: n.summary, body: n.body })) };
    }

    NotificationServer {
        id: server
        bodySupported: true
        actionsSupported: false
        imageSupported: false
        keepOnReload: false
        onNotification: n => {
            n.tracked = true;
            const next = Object.assign({}, center.times);
            next[n.id] = Date.now();
            center.times = next;
            center.now = Date.now();
            center.latest = n;
            center.selectedId = n.id;
            if (!center.shell.notificationsOpen) {
                toastHide.stop();
                center.toastShown = true;
                Qt.callLater(() => { center.toastWanted = true; });
                toastTimer.restart();
            }
        }
    }
    Timer { interval: 30000; running: center.count > 0; repeat: true; onTriggered: center.now = Date.now() }
    Timer { id: toastTimer; interval: 4000; onTriggered: { center.toastWanted = false; toastHide.restart(); } }
    Timer { id: toastHide; interval: Theme.motionMs + 160; onTriggered: center.toastShown = center.toastWanted }

    // ---------- toast ----------
    PanelWindow {
        visible: center.toastShown && center.latest !== null
        anchors { top: true; right: true }
        // Quiet's toast sits flush under the bar on the 40-unit grid, like its panels.
        margins { top: Theme.classic ? 68 : Theme.studio ? 62 : 40; right: Theme.quiet ? 0 : 12 }
        implicitWidth: Theme.quiet ? 360 : 340
        implicitHeight: Theme.quiet ? 80 : 76
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "kirios-toast"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        color: "transparent"
        Rectangle {
            width: Theme.quiet ? parent.width : parent.width - 8
            height: Theme.quiet ? parent.height : parent.height - 8
            color: Theme.panel
            radius: Theme.studio ? 14 : Theme.quiet ? 0 : Theme.radius
            border.color: Theme.border
            opacity: center.toastWanted ? 1 : 0
            // Studio slides the note in from the right; Quiet only fades.
            x: center.toastWanted || !Theme.studio ? 0 : 120
            Behavior on x { NumberAnimation { duration: Theme.motionMs > 0 ? 500 : 0; easing.type: Easing.OutBack } }
            Behavior on opacity { NumberAnimation { duration: Theme.motionMs } }
            Rectangle { width: Theme.studio ? 6 : 4; height: parent.height; color: Theme.studio ? Theme.signature : Theme.accent }
            Text { x: 16; y: 9; width: parent.width - 28; elide: Text.ElideRight; text: center.latest ? (center.latest.appName || "Notification").toUpperCase() : ""; color: Theme.muted; font.family: center.mono; font.pixelSize: 10; font.letterSpacing: 1 }
            Text { x: 16; y: 25; width: parent.width - 28; elide: Text.ElideRight; text: center.latest ? center.latest.summary : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 13; font.bold: true }
            Text { x: 16; y: 44; width: parent.width - 28; elide: Text.ElideRight; text: center.latest ? center.latest.body : ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            MouseArea { anchors.fill: parent; onClicked: { toastTimer.stop(); center.toastWanted = false; toastHide.restart(); } }
        }
    }

    // ---------- history ----------
    PanelWindow {
        id: panel
        property bool shown: false
        property bool revealed: false
        readonly property bool want: center.shell.notificationsOpen && !Theme.classic
        onWantChanged: {
            if (want) {
                hide.stop();
                // Map afresh when reopened while closing, to regain the keyboard.
                shown = false;
                shown = true;
                center.now = Date.now();
                center.toastWanted = false;
                center.toastShown = false;
                Qt.callLater(() => { panel.revealed = panel.want; });
            } else {
                revealed = false;
                if (Theme.motionMs > 0) hide.restart();
                else shown = false;
            }
        }
        Timer { id: hide; interval: Theme.motionMs + 40; onTriggered: panel.shown = panel.want }
        OutsideClose {
            open: panel.want
            onDismissed: center.shell.notificationsOpen = false
        }
        visible: shown
        anchors { top: true; right: true; bottom: Theme.quiet }
        margins { top: Theme.studio ? 60 : 40; right: Theme.studio ? 12 : 0 }
        implicitWidth: Theme.studio ? 560 : 360
        implicitHeight: Theme.studio ? 40 + 22 + Math.max(1, center.sources.length) * 40 + 96 + 48 : 0
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "kirios-notifications"
        WlrLayershell.keyboardFocus: want ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None
        color: "transparent"

        Rectangle {
            id: sheet
            anchors.fill: parent
            clip: true
            color: Theme.studio ? Theme.background : Theme.panel
            radius: Theme.studio ? 18 : 0
            focus: panel.want
            Keys.onEscapePressed: center.shell.notificationsOpen = false
            Keys.onDeletePressed: center.dismissSelected()
            opacity: panel.revealed ? 1 : 0
            scale: panel.revealed || !Theme.studio ? 1 : 0.9
            transformOrigin: Item.TopRight
            transform: Translate {
                y: panel.revealed ? 0 : (Theme.studio ? -14 : -6)
                Behavior on y { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutCubic } }
            }
            Behavior on opacity { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutCubic } }
            Behavior on scale { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutBack } }

            Rectangle {
                id: head
                width: parent.width; height: 40; color: Theme.panel
                topLeftRadius: sheet.radius
                topRightRadius: sheet.radius
                Text { x: Theme.studio ? 14 : 12; height: 40; verticalAlignment: Text.AlignVCenter; text: Theme.studio ? "EVENT TIMELINE" : "Notifications"; color: Theme.studio ? Theme.accent : Theme.text; font.family: Theme.font; font.pixelSize: 13; font.bold: true }
                Text { anchors { right: parent.right; rightMargin: 14 } height: 40; verticalAlignment: Text.AlignVCenter; text: center.count + (center.count === 1 ? " EVENT" : " EVENTS"); color: Theme.muted; font.family: center.mono; font.pixelSize: 10; font.letterSpacing: 1 }
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
            }
            Text {
                visible: center.count === 0
                y: 80; width: parent.width; horizontalAlignment: Text.AlignHCenter
                text: Theme.studio ? "The timeline is clear." : "No notifications."
                color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
            }

            // ---------- Quiet: plain rows ----------
            Flickable {
                visible: Theme.quiet
                y: 40; width: parent.width; height: parent.height - 80
                contentHeight: rows.height
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: rows
                    width: parent.width
                    Repeater {
                        model: Theme.quiet ? center.items : []
                        delegate: Item {
                            id: row
                            required property var modelData
                            readonly property bool on: center.selectedItem === modelData
                            width: sheet.width; height: 72
                            Rectangle { visible: row.on; width: 3; height: parent.height; color: Theme.accent }
                            Text { x: 12; y: 10; text: (row.modelData.appName || "Unknown").toUpperCase(); color: Theme.muted; font.family: center.mono; font.pixelSize: 10; font.letterSpacing: 1 }
                            Text { anchors { right: parent.right; rightMargin: 52 } y: 10; text: center.ageText(row.modelData).toUpperCase(); color: Theme.muted; font.family: center.mono; font.pixelSize: 10 }
                            Text { x: 12; y: 27; width: parent.width - 64; elide: Text.ElideRight; text: row.modelData.summary; color: Theme.text; font.family: Theme.font; font.pixelSize: 13; font.bold: true }
                            Text { x: 12; y: 46; width: parent.width - 64; elide: Text.ElideRight; text: row.modelData.body; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                            MouseArea { anchors.fill: parent; onClicked: center.selectedId = row.modelData.id }
                            Rectangle {
                                anchors.right: parent.right
                                width: 40; height: parent.height
                                color: closeArea.containsMouse ? Theme.text : "transparent"
                                Rectangle { width: 1; height: parent.height; color: Theme.border; opacity: 0.15 }
                                Glyph { anchors.centerIn: parent; name: "close"; size: 16; color: closeArea.containsMouse ? Theme.panel : Theme.text }
                                MouseArea { id: closeArea; anchors.fill: parent; hoverEnabled: true; onClicked: row.modelData.dismiss() }
                            }
                            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border; opacity: 0.15 }
                        }
                    }
                }
            }
            Rectangle {
                visible: Theme.quiet
                anchors.bottom: parent.bottom
                width: parent.width; height: 40
                color: clearArea.containsMouse && center.count > 0 ? Theme.text : Theme.panel
                Rectangle { width: parent.width; height: 1; color: Theme.border }
                Text { anchors.centerIn: parent; text: center.count > 0 ? "Clear all" : "Delete dismisses the selected row  ·  Esc closes"; color: clearArea.containsMouse && center.count > 0 ? Theme.panel : Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                MouseArea { id: clearArea; anchors.fill: parent; hoverEnabled: true; onClicked: center.clear() }
            }

            // ---------- Studio: source tracks over the last hour ----------
            Column {
                id: timeline
                visible: Theme.studio
                y: 40; width: parent.width
                // Named to avoid the header's id, which would shadow a property called "head".
                readonly property int headWidth: 128
                readonly property int outWidth: 34
                readonly property real track: timeline.width - timeline.headWidth - timeline.outWidth
                Rectangle {
                    width: parent.width; height: 22; color: Theme.panel
                    Text { x: 12; height: 22; verticalAlignment: Text.AlignVCenter; text: "SOURCE"; color: Theme.muted; font.family: center.mono; font.pixelSize: 10 }
                    Repeater {
                        model: ["60m", "45m", "30m", "15m"]
                        delegate: Item {
                            required property string modelData
                            required property int index
                            x: timeline.headWidth + timeline.track / 4 * index; height: 22
                            Rectangle { width: 1; height: 22; color: Theme.border }
                            Text { x: 5; height: 22; verticalAlignment: Text.AlignVCenter; text: modelData; color: Theme.muted; font.family: center.mono; font.pixelSize: 10 }
                        }
                    }
                    Text { x: parent.width - timeline.outWidth; width: timeline.outWidth; height: 22; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; text: "now"; color: Theme.muted; font.family: center.mono; font.pixelSize: 10 }
                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
                }
                Repeater {
                    model: Theme.studio ? center.sources : []
                    delegate: Item {
                        id: lane
                        required property string modelData
                        required property int index
                        readonly property color tone: center.tone(modelData)
                        readonly property var notes: center.items.filter(n => (n.appName || "Unknown") === modelData)
                        width: timeline.width; height: 40
                        opacity: panel.revealed ? 1 : 0
                        transform: Translate {
                            x: panel.revealed ? 0 : 34
                            Behavior on x { NumberAnimation { duration: Theme.motionMs > 0 ? Theme.motionMs + lane.index * 45 : 0; easing.type: Easing.OutCubic } }
                        }
                        Behavior on opacity { NumberAnimation { duration: Theme.motionMs > 0 ? Theme.motionMs + lane.index * 45 : 0 } }
                        Rectangle {
                            width: timeline.headWidth; height: 40; color: Theme.panel
                            Rectangle { width: 5; height: 40; color: lane.tone }
                            Text { x: 14; width: parent.width - 20; height: 40; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight; text: lane.modelData; color: Theme.text; font.family: Theme.font; font.pixelSize: 12; font.bold: true }
                            Rectangle { anchors.right: parent.right; width: 1; height: 40; color: Theme.border }
                        }
                        Item {
                            x: timeline.headWidth; width: timeline.track; height: 40
                            clip: true
                            Repeater {
                                model: 4
                                delegate: Rectangle { required property int index; x: timeline.track / 4 * index; width: 1; height: 40; color: Theme.border; opacity: 0.5 }
                            }
                            Repeater {
                                model: lane.notes
                                delegate: Rectangle {
                                    id: note
                                    required property var modelData
                                    readonly property bool on: center.selectedItem === modelData
                                    width: timeline.track * 0.27; height: 26; y: 7; radius: 5
                                    x: timeline.track * (1 - Math.min(0.73, center.age(modelData) / 60)) - width
                                    color: lane.tone
                                    border.width: on ? 2.5 : 0
                                    border.color: Theme.text
                                    scale: noteArea.containsMouse ? 1.05 : 1
                                    Behavior on scale { NumberAnimation { duration: Theme.motionMs > 0 ? 160 : 0 } }
                                    Text { x: 7; width: parent.width - 12; height: 26; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight; text: note.modelData.summary; color: Theme.background; font.family: center.mono; font.pixelSize: 10 }
                                    MouseArea { id: noteArea; anchors.fill: parent; hoverEnabled: true; onClicked: center.selectedId = note.modelData.id }
                                }
                            }
                        }
                        Text { x: parent.width - timeline.outWidth; width: timeline.outWidth; height: 40; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; text: lane.notes.length; color: lane.tone; font.family: center.mono; font.pixelSize: 12 }
                        Rectangle { x: parent.width - timeline.outWidth; width: 1; height: 40; color: Theme.border }
                        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.surface }
                    }
                }
                Item {
                    visible: center.selectedItem !== null
                    width: parent.width; height: 96
                    Rectangle {
                        x: 12; y: 12; width: parent.width - 24; height: 72; radius: 12
                        color: Theme.panel
                        Rectangle { width: 5; height: parent.height; color: center.selectedItem ? center.tone(center.selectedItem.appName || "Unknown") : Theme.accent }
                        Text { x: 16; y: 9; text: center.selectedItem ? ((center.selectedItem.appName || "Unknown") + "  ·  " + center.ageText(center.selectedItem)).toUpperCase() : ""; color: Theme.muted; font.family: center.mono; font.pixelSize: 10; font.letterSpacing: 1 }
                        Text { x: 16; y: 26; width: parent.width - 130; elide: Text.ElideRight; text: center.selectedItem ? center.selectedItem.summary : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.bold: true }
                        Text { x: 16; y: 46; width: parent.width - 130; elide: Text.ElideRight; text: center.selectedItem ? center.selectedItem.body : ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        Rectangle {
                            anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                            width: 84; height: 28; radius: 14
                            color: dismissArea.containsMouse ? Theme.accent : Theme.surface
                            Text { anchors.centerIn: parent; text: "Dismiss"; color: dismissArea.containsMouse ? Theme.background : Theme.text; font.family: Theme.font; font.pixelSize: 12; font.bold: true }
                            MouseArea { id: dismissArea; anchors.fill: parent; hoverEnabled: true; onClicked: center.dismissSelected() }
                        }
                    }
                }
                Item {
                    width: parent.width; height: 48
                    Text { x: 14; height: 36; verticalAlignment: Text.AlignVCenter; text: "Delete dismisses the selected note  ·  Esc closes"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    Rectangle {
                        visible: center.count > 0
                        anchors { right: parent.right; rightMargin: 12 }
                        y: 4; width: 84; height: 28; radius: 14
                        color: clearPill.containsMouse ? Theme.accent : Theme.surface
                        Text { anchors.centerIn: parent; text: "Clear all"; color: clearPill.containsMouse ? Theme.background : Theme.text; font.family: Theme.font; font.pixelSize: 12; font.bold: true }
                        MouseArea { id: clearPill; anchors.fill: parent; hoverEnabled: true; onClicked: center.clear() }
                    }
                }
            }
            // Drawn last so headers and footers cannot cover the outline or its corners.
            Rectangle { anchors.fill: parent; radius: parent.radius; color: "transparent"; border.color: Theme.border; border.width: 1 }
        }
    }
}
