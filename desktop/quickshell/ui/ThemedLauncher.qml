import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Wayland

// The launcher for Quiet and Studio. Quiet is an index grid with a category
// column. Studio is an arrangement: categories are foldable tracks and each
// application is a clip. Both read the same installed desktop entries and
// launch through the shell's UWSM path; typed text is only ever a filter.
PanelWindow {
    id: launcher
    required property var shell
    readonly property string mono: "DejaVu Sans Mono"
    readonly property var pinnedIds: ["foot", "thunar", "firefox"]
    // First match wins, so a terminal lands in Code before System.
    readonly property var groups: [
        { name: "Mix", glyph: "wave", cats: ["Audio", "Music", "Midi", "Mixer", "Sequencer"] },
        { name: "Stage", glyph: "cube", cats: ["Video", "Graphics", "3DGraphics", "AudioVideo"] },
        { name: "Code", glyph: "code", cats: ["Development", "TerminalEmulator", "IDE"] },
        { name: "Internet", glyph: "globe", cats: ["Network", "WebBrowser", "Email"] },
        { name: "Office", glyph: "doc", cats: ["Office"] },
        { name: "System", glyph: "folder", cats: ["System", "Settings", "Utility", "FileManager", "Core"] },
        { name: "Other", glyph: "app", cats: [] }
    ]
    function groupOf(entry) {
        for (const g of groups)
            if (g.cats.some(c => entry.categories.indexOf(c) >= 0)) return g.name;
        return "Other";
    }
    function glyphOf(entry) { return groups.find(g => g.name === groupOf(entry)).glyph; }
    function tone(name) {
        const a = Theme.palette.accents;
        return ({ Pinned: Theme.signature, Mix: Theme.signature, Stage: a.blue, Code: Theme.accent, Internet: a.amber, Office: a.blue })[name] || Theme.muted;
    }

    property string category: "All"
    property var folded: ({})
    property int selected: 0
    readonly property bool searching: shell.query.trim() !== ""
    readonly property var matches: shell.matches
    readonly property var lanes: {
        const out = [];
        if (!searching) {
            const pinned = pinnedIds.map(id => matches.find(e => e.id === id)).filter(e => e !== undefined);
            if (pinned.length > 0) out.push({ name: "Pinned", glyph: "grid", entries: pinned });
        }
        for (const g of groups) {
            const entries = matches.filter(e => groupOf(e) === g.name);
            if (entries.length > 0) out.push({ name: g.name, glyph: g.glyph, entries: entries });
        }
        return out;
    }
    function open(name) { return searching || !folded[name]; }
    readonly property var quietEntries: matches.filter(e => category === "All" || groupOf(e) === category)
    // Every selectable item with its position, for two-dimensional arrow keys.
    readonly property var flat: {
        const out = [];
        if (Theme.quiet)
            quietEntries.forEach((e, i) => out.push({ entry: e, lane: 0, slot: i }));
        else
            lanes.forEach((l, li) => { if (open(l.name)) l.entries.forEach((e, i) => out.push({ entry: e, lane: li, slot: i })); });
        return out;
    }
    readonly property int current: Math.max(0, Math.min(flat.length - 1, selected))
    readonly property string selectedName: flat.length > 0 ? flat[current].entry.name : ""
    function flatIndex(lane, slot) { return flat.findIndex(f => f.lane === lane && f.slot === slot); }
    function move(dx, dy) {
        if (flat.length === 0) return;
        navigating = true;
        let i = current;
        if (dx !== 0) {
            i = Math.max(0, Math.min(flat.length - 1, i + dx));
        } else {
            const c = flat[i];
            let best = -1, score = 1e9;
            flat.forEach((f, k) => {
                const rows = ((f.lane - c.lane) * 1000 + Math.floor(f.slot / 4) - Math.floor(c.slot / 4)) * dy;
                if (rows > 0) {
                    const s = rows * 10 + Math.abs(f.slot % 4 - c.slot % 4);
                    if (s < score) { score = s; best = k; }
                }
            });
            if (best >= 0) i = best;
        }
        selected = i;
    }
    // Only keyboard movement scrolls; opening and typing start at the top.
    property bool navigating: false
    function reveal(y, h) {
        if (!navigating || flick.height <= 0) return;
        const limit = Math.max(0, flick.contentHeight - flick.height);
        if (y < flick.contentY) flick.contentY = Math.max(0, y - 6);
        else if (y + h > flick.contentY + flick.height) flick.contentY = Math.min(limit, y + h - flick.height + 6);
    }
    function accept() { if (flat.length > 0) shell.launch(flat[current].entry); }

    // The surface stays mapped while its closing transition runs.
    property bool shown: false
    property bool revealed: false
    readonly property bool want: shell.launcherOpen && !Theme.classic
    onWantChanged: {
        if (want) {
            hide.stop();
            // Map afresh when reopened while closing, to regain the keyboard.
            shown = false;
            shown = true;
            field.text = "";
            selected = 0;
            category = "All";
            navigating = false;
            flick.contentY = 0;
            Qt.callLater(() => { launcher.revealed = launcher.want; field.forceActiveFocus(); });
        } else {
            revealed = false;
            if (Theme.motionMs > 0) hide.restart();
            else shown = false;
        }
    }
    Timer { id: hide; interval: Theme.motionMs + 40; onTriggered: launcher.shown = launcher.want }
    OutsideClose {
        open: launcher.want
        onDismissed: launcher.shell.launcherOpen = false
    }

    visible: shown
    anchors.top: true
    margins.top: Theme.studio ? 92 : 120
    // Never wider than the screen, with a 24-unit margin on each side.
    implicitWidth: Math.min(Theme.studio ? 840 : 720, screen.width - 48)
    implicitHeight: Theme.studio ? 52 + 424 + 30 : 40 + 400
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kirios-launcher"
    WlrLayershell.keyboardFocus: want ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None
    color: "transparent"

    Rectangle {
        id: sheet
        anchors.fill: parent
        clip: true
        color: Theme.studio ? Theme.background : Theme.panel
        radius: Theme.studio ? 20 : 0
        border.color: Theme.border
        border.width: 1
        // Quiet: short fade and drop. Studio: pop in from below with overshoot.
        opacity: launcher.revealed ? 1 : 0
        scale: launcher.revealed || !Theme.studio ? 1 : 0.86
        transform: Translate {
            y: launcher.revealed ? 0 : (Theme.studio ? 24 : -6)
            Behavior on y { NumberAnimation { duration: Theme.motionMs; easing.type: Theme.studio ? Easing.OutBack : Easing.OutCubic } }
        }
        Behavior on opacity { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutCubic } }
        Behavior on scale { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutBack } }

        Rectangle {
            id: head
            width: parent.width
            height: Theme.studio ? 52 : 40
            color: Theme.panel
            topLeftRadius: sheet.radius
            topRightRadius: sheet.radius
            Glyph { x: 14; anchors.verticalCenter: parent.verticalCenter; name: Theme.studio ? "wave" : "grid"; size: 18; color: Theme.studio ? Theme.accent : Theme.text }
            TextField {
                id: field
                x: 42; width: parent.width - 42 - hint.width - 24; height: parent.height
                placeholderText: Theme.studio ? "Search the arrangement" : "Search applications"
                Accessible.name: "Search installed applications"
                font.family: Theme.font; font.pixelSize: 16
                color: Theme.text
                placeholderTextColor: Theme.muted
                background: Item {}
                onTextChanged: { launcher.shell.query = text; launcher.navigating = false; launcher.selected = 0; flick.contentY = 0; }
                onAccepted: launcher.accept()
                Keys.onEscapePressed: launcher.shell.launcherOpen = false
                Keys.onDownPressed: launcher.move(0, 1)
                Keys.onUpPressed: launcher.move(0, -1)
                // Left and Right move the selection only while the query is
                // empty, so they still move the text cursor when typing.
                Keys.onLeftPressed: event => { if (text.length === 0) launcher.move(-1, 0); else event.accepted = false; }
                Keys.onRightPressed: event => { if (text.length === 0) launcher.move(1, 0); else event.accepted = false; }
            }
            Text {
                id: hint
                anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                text: launcher.matches.length + " of " + launcher.shell.applications.length + "  ·  arrows, Enter"
                color: Theme.muted; font.family: launcher.mono; font.pixelSize: 11
            }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
        }

        // Quiet's category column.
        Column {
            id: cats
            visible: Theme.quiet
            y: head.height
            width: 160
            Repeater {
                model: ["All"].concat(launcher.groups.map(g => g.name).filter(n => launcher.matches.some(e => launcher.groupOf(e) === n)))
                delegate: Rectangle {
                    id: cat
                    required property string modelData
                    readonly property bool on: launcher.category === modelData
                    width: 160; height: 40
                    color: on ? Theme.accent : catArea.containsMouse ? Theme.highlight : "transparent"
                    Text { x: 12; height: 40; verticalAlignment: Text.AlignVCenter; text: cat.modelData; color: cat.on ? Theme.panel : Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                    Text {
                        anchors { right: parent.right; rightMargin: 12 }
                        height: 40; verticalAlignment: Text.AlignVCenter
                        text: cat.modelData === "All" ? launcher.matches.length : launcher.matches.filter(e => launcher.groupOf(e) === cat.modelData).length
                        color: cat.on ? Theme.panel : Theme.muted; font.family: launcher.mono; font.pixelSize: 11
                    }
                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border; opacity: 0.15 }
                    MouseArea { id: catArea; anchors.fill: parent; hoverEnabled: true; onClicked: { launcher.category = cat.modelData; launcher.selected = 0; flick.contentY = 0; field.forceActiveFocus(); } }
                }
            }
        }
        Rectangle { visible: Theme.quiet; x: 160; y: head.height; width: 1; height: parent.height - head.height; color: Theme.border }

        Flickable {
            id: flick
            x: Theme.quiet ? 161 : 0
            y: head.height
            width: parent.width - x
            height: parent.height - head.height - (Theme.studio ? 30 : 0)
            contentHeight: Theme.quiet ? cells.height : tracks.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Behavior on contentY { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutCubic } }

            // ---------- Quiet: numbered cells, four to a row ----------
            Grid {
                id: cells
                visible: Theme.quiet
                columns: 4
                Repeater {
                    model: Theme.quiet ? launcher.quietEntries : []
                    delegate: Rectangle {
                        id: cell
                        required property var modelData
                        required property int index
                        readonly property bool on: launcher.current === index
                        width: Math.floor(flick.width / 4); height: 80
                        color: on ? Theme.accent : cellArea.containsMouse ? Theme.highlight : "transparent"
                        onOnChanged: if (on) launcher.reveal(y, height)
                        Glyph { x: 12; y: 10; name: launcher.glyphOf(cell.modelData); size: 18; color: cell.on ? Theme.panel : Theme.text }
                        Text { anchors { right: parent.right; rightMargin: 10 } y: 10; text: String(cell.index + 1).padStart(2, "0"); color: cell.on ? Theme.panel : Theme.muted; font.family: launcher.mono; font.pixelSize: 11 }
                        Text { x: 12; y: 42; width: parent.width - 24; elide: Text.ElideRight; text: cell.modelData.name; color: cell.on ? Theme.panel : Theme.text; font.family: Theme.font; font.pixelSize: 13; font.bold: true }
                        Text { x: 12; y: 59; width: parent.width - 24; elide: Text.ElideRight; text: cell.modelData.genericName || launcher.groupOf(cell.modelData); color: cell.on ? Theme.panel : Theme.muted; font.family: Theme.font; font.pixelSize: 11 }
                        Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Theme.border; opacity: 0.15 }
                        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border; opacity: 0.15 }
                        MouseArea { id: cellArea; anchors.fill: parent; hoverEnabled: true; onClicked: launcher.shell.launch(cell.modelData) }
                    }
                }
            }

            // ---------- Studio: foldable tracks of clips ----------
            Column {
                id: tracks
                visible: Theme.studio
                width: flick.width
                Repeater {
                    model: Theme.studio ? launcher.lanes : []
                    delegate: Item {
                        id: lane
                        required property var modelData
                        required property int index
                        readonly property bool isOpen: launcher.open(modelData.name)
                        readonly property color tone: launcher.tone(modelData.name)
                        width: tracks.width
                        height: isOpen ? Math.max(48, Math.ceil(modelData.entries.length / 4) * 41 + 7) : 34
                        opacity: launcher.revealed ? 1 : 0
                        transform: Translate {
                            x: launcher.revealed ? 0 : 34
                            Behavior on x { NumberAnimation { duration: Theme.motionMs > 0 ? Theme.motionMs + lane.index * 45 : 0; easing.type: Easing.OutCubic } }
                        }
                        Behavior on opacity { NumberAnimation { duration: Theme.motionMs > 0 ? Theme.motionMs + lane.index * 45 : 0 } }
                        Behavior on height { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutCubic } }
                        clip: true
                        Rectangle {
                            width: 112; height: parent.height; color: laneArea.containsMouse ? Theme.highlight : Theme.panel
                            Rectangle { width: 5; height: parent.height; color: lane.tone }
                            Text { x: 14; y: 9; text: (lane.isOpen ? "▾ " : "▸ ") + lane.modelData.name; color: Theme.text; font.family: Theme.font; font.pixelSize: 12; font.bold: true }
                            Text { anchors { right: parent.right; rightMargin: 8 } y: 10; text: lane.modelData.entries.length; color: Theme.muted; font.family: launcher.mono; font.pixelSize: 10 }
                            Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Theme.border }
                            MouseArea {
                                id: laneArea
                                anchors.fill: parent; hoverEnabled: true
                                onClicked: {
                                    const next = Object.assign({}, launcher.folded);
                                    next[lane.modelData.name] = !next[lane.modelData.name];
                                    launcher.folded = next;
                                    launcher.selected = 0;
                                    field.forceActiveFocus();
                                }
                            }
                        }
                        Text { visible: !lane.isOpen; x: 124; height: parent.height; verticalAlignment: Text.AlignVCenter; text: lane.modelData.entries.length + " clips folded"; color: Theme.muted; font.family: launcher.mono; font.pixelSize: 11 }
                        Grid {
                            visible: lane.isOpen
                            x: 117; y: 5
                            columns: 4
                            spacing: 5
                            Repeater {
                                model: lane.modelData.entries
                                delegate: Rectangle {
                                    id: clip
                                    required property var modelData
                                    required property int index
                                    readonly property bool on: launcher.revealed && launcher.flatIndex(lane.index, index) === launcher.current
                                    width: Math.floor((tracks.width - 112 - 10 - 15) / 4); height: 36
                                    radius: 8
                                    color: on ? lane.tone : Qt.tint(Theme.background, Qt.alpha(lane.tone, 0.2))
                                    border.width: on ? 2.5 : 1.5
                                    border.color: on ? Theme.signature : lane.tone
                                    y: clipArea.containsMouse && !on ? -2 : 0
                                    Behavior on color { ColorAnimation { duration: Theme.motionMs > 0 ? 160 : 0 } }
                                    onOnChanged: if (on) launcher.reveal(lane.y + 5 + y, height)
                                    Glyph { x: 9; anchors.verticalCenter: parent.verticalCenter; name: launcher.glyphOf(clip.modelData); size: 17; color: clip.on ? Theme.background : lane.tone }
                                    Text { x: 34; y: 4; width: parent.width - 42; elide: Text.ElideRight; text: clip.modelData.name; color: clip.on ? Theme.background : Theme.text; font.family: Theme.font; font.pixelSize: 12; font.bold: true }
                                    Text { x: 34; y: 20; width: parent.width - 42; elide: Text.ElideRight; text: clip.modelData.genericName || launcher.groupOf(clip.modelData); color: clip.on ? Theme.background : Theme.muted; font.family: launcher.mono; font.pixelSize: 9 }
                                    MouseArea { id: clipArea; anchors.fill: parent; hoverEnabled: true; onClicked: launcher.shell.launch(clip.modelData) }
                                }
                            }
                        }
                        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.surface }
                    }
                }
            }
        }

        Text {
            visible: launcher.flat.length === 0
            x: flick.x; y: head.height + 40; width: flick.width
            horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
            text: launcher.matches.length === 0 ? "No application matches “" + field.text + "”. Search text is never run as a command." : "Every track is folded."
            color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
        }
        Rectangle {
            visible: Theme.studio
            anchors.bottom: parent.bottom
            width: parent.width; height: 30
            color: Theme.panel
            bottomLeftRadius: sheet.radius
            bottomRightRadius: sheet.radius
            Rectangle { width: parent.width; height: 1; color: Theme.border }
            Text { x: 14; height: 30; verticalAlignment: Text.AlignVCenter; text: "Tracks are categories  ·  click a track name to fold it"; color: Theme.muted; font.family: launcher.mono; font.pixelSize: 10 }
        }
        // Drawn last so headers and footers cannot cover the outline or its corners.
        Rectangle { anchors.fill: parent; radius: parent.radius; color: "transparent"; border.color: Theme.border; border.width: 1 }
    }
}
