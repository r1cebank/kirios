import QtQuick
import Quickshell
import Quickshell.Wayland

// The controls for Quiet and Studio. Every row is a setting that changes these
// experiences: three saved choices, and reduced motion for the session. The
// classic panel's clock, panel-position and label settings do not apply here. Quiet lays them out as a
// grid of cells; Studio as editor lanes. Both name every choice: a lane shows each
// one as an outlined slot, and its solid note sits on the current one.
PanelWindow {
    id: panel
    required property var shell
    readonly property bool revealed: shell.appearanceRevealed && !Theme.classic
    readonly property string mono: "DejaVu Sans Mono"
    readonly property var rows: [
        { id: "ACC", label: "Accent", field: "accent", values: ["blue", "teal", "amber"] },
        { id: "WAL", label: "Wallpaper", field: "wallpaper", values: ["geometry", "plain"] },
        { id: "EXP", label: "Experience", session: "experience", values: ["classic", "quiet", "studio"] },
        { id: "MOT", label: "Reduced motion", session: "motion", values: [false, true] }
    ]
    function current(row) { return row.session === "experience" ? Experience.name : row.session === "motion" ? Experience.reducedMotion : Preferences.value[row.field]; }
    function locked(row) { return row.session === undefined && (Preferences.busy || (row.field === "accent" && Theme.accentFixed)); }
    function choose(row, value) {
        if (locked(row) || current(row) === value) return;
        if (row.session === "experience") shell.switchExperience(value);
        else if (row.session === "motion") Experience.reducedMotion = value;
        else Preferences.set(row.field, value);
    }
    OutsideClose {
        open: panel.shell.appearanceOpen && !Theme.classic
        onDismissed: panel.shell.appearanceOpen = false
    }
    onRevealedChanged: if (revealed && Theme.studio && Theme.motionMs > 0) sweep.restart()

    visible: shell.appearanceShown && !Theme.classic
    anchors { top: true; right: true }
    margins { top: Theme.studio ? 60 : 40; right: Theme.studio ? 12 : 0 }
    implicitWidth: Theme.studio ? 580 : 360
    implicitHeight: Theme.studio ? 40 + 22 + rows.length * 44 + 40 : 40 + rows.length * 40 + 40
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kirios-controls"
    WlrLayershell.keyboardFocus: shell.appearanceOpen && !Theme.classic ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None
    color: "transparent"

    Rectangle {
        id: sheet
        anchors.fill: parent
        clip: true
        color: Theme.studio ? Theme.background : Theme.panel
        radius: Theme.studio ? 18 : 0
        focus: panel.shell.appearanceOpen && !Theme.classic
        Keys.onEscapePressed: panel.shell.appearanceOpen = false
        // Quiet: 140 ms fade and a 6-unit drop. Studio: 380 ms, grows from the
        // top-right corner with overshoot. Zero duration means immediate.
        opacity: panel.revealed ? 1 : 0
        scale: panel.revealed || !Theme.studio ? 1 : 0.9
        transformOrigin: Item.TopRight
        transform: Translate {
            y: panel.revealed ? 0 : (Theme.studio ? -14 : -6)
            Behavior on y { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutCubic } }
        }
        Behavior on opacity { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutCubic } }
        Behavior on scale { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutBack } }

        // ---------- Quiet ----------
        Column {
            visible: Theme.quiet
            width: parent.width
            Item {
                width: parent.width; height: 40
                Text { x: 12; height: 40; verticalAlignment: Text.AlignVCenter; text: "Controls"; color: Theme.text; font.family: Theme.font; font.pixelSize: 13; font.bold: true }
                Text { anchors.right: parent.right; anchors.rightMargin: 12; height: 40; verticalAlignment: Text.AlignVCenter; text: "APPEARANCE"; color: Theme.muted; font.family: panel.mono; font.pixelSize: 10; font.letterSpacing: 1 }
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
            }
            Repeater {
                model: panel.rows
                delegate: Item {
                    id: qrow
                    required property var modelData
                    width: sheet.width; height: 40
                    Text { x: 12; height: 40; verticalAlignment: Text.AlignVCenter; text: qrow.modelData.label; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                    Row {
                        anchors.right: parent.right
                        opacity: panel.locked(qrow.modelData) ? 0.45 : 1
                        Repeater {
                            model: qrow.modelData.values
                            delegate: Rectangle {
                                id: qcell
                                required property var modelData
                                readonly property bool on: panel.current(qrow.modelData) === modelData
                                width: 72; height: 40
                                color: on ? Theme.accent : qcellArea.containsMouse ? Theme.highlight : "transparent"
                                Behavior on color { ColorAnimation { duration: Theme.motionMs } }
                                Rectangle { width: 1; height: parent.height; color: Theme.border; opacity: 0.15 }
                                Row {
                                    anchors.centerIn: parent
                                    spacing: 6
                                    Rectangle {
                                        visible: qrow.modelData.field === "accent"
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 8; height: 8
                                        color: visible ? Theme.palette.accents[qcell.modelData] : "transparent"
                                        border.color: Theme.panel; border.width: qcell.on ? 1 : 0
                                    }
                                    Text { text: Preferences.label(qcell.modelData); color: qcell.on ? Theme.panel : Theme.text; font.family: Theme.font; font.pixelSize: 12 }
                                }
                                MouseArea { id: qcellArea; anchors.fill: parent; hoverEnabled: true; onClicked: panel.choose(qrow.modelData, qcell.modelData) }
                            }
                        }
                    }
                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border; opacity: 0.15 }
                }
            }
            Text {
                x: 12; width: parent.width - 24; height: 40
                verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
                text: Preferences.error.length > 0 ? Preferences.error : "Reduced motion lasts for this session. Esc closes."
                color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
            }
        }

        // ---------- Studio ----------
        Column {
            id: lanes
            visible: Theme.studio
            width: parent.width
            readonly property int head: 168
            readonly property int out: 64
            Rectangle {
                width: parent.width; height: 40; color: Theme.panel
                topLeftRadius: sheet.radius
                topRightRadius: sheet.radius
                Text { x: 14; height: 40; verticalAlignment: Text.AlignVCenter; text: "KIRI MIXER"; color: Theme.accent; font.family: Theme.font; font.pixelSize: 13; font.bold: true; font.letterSpacing: 0.6 }
                Text { anchors.right: parent.right; anchors.rightMargin: 14; height: 40; verticalAlignment: Text.AlignVCenter; text: "APPEARANCE"; color: Theme.muted; font.family: panel.mono; font.pixelSize: 10; font.letterSpacing: 1 }
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
            }
            Rectangle {
                width: parent.width; height: 22; color: Theme.panel
                Text { x: 12; height: 22; verticalAlignment: Text.AlignVCenter; text: "TRACK"; color: Theme.muted; font.family: panel.mono; font.pixelSize: 10 }
                Repeater {
                    model: 8
                    delegate: Item {
                        required property int index
                        x: lanes.head + (sheet.width - lanes.head - lanes.out) / 8 * index
                        height: 22
                        Rectangle { width: 1; height: 22; color: Theme.border }
                        Text { x: 5; height: 22; verticalAlignment: Text.AlignVCenter; text: index + 1; color: Theme.muted; font.family: panel.mono; font.pixelSize: 10 }
                    }
                }
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
            }
            Repeater {
                model: panel.rows
                delegate: Item {
                    id: lane
                    required property var modelData
                    required property int index
                    readonly property int count: modelData.values.length
                    readonly property int at: Math.max(0, modelData.values.indexOf(panel.current(modelData)))
                    readonly property color tone: [Theme.accent, Theme.signature, Theme.palette.accents.amber, Theme.palette.accents.blue][index % 4]
                    readonly property real trackWidth: sheet.width - lanes.head - lanes.out
                    readonly property real slotWidth: trackWidth / count
                    readonly property bool fixed: modelData.field === "accent" && Theme.accentFixed
                    width: sheet.width; height: 44
                    // Lanes arrive one after another when the panel opens.
                    opacity: panel.revealed ? 1 : 0
                    transform: Translate {
                        x: panel.revealed ? 0 : 34
                        Behavior on x { NumberAnimation { duration: Theme.motionMs > 0 ? Theme.motionMs + lane.index * 45 : 0; easing.type: Easing.OutCubic } }
                    }
                    Behavior on opacity { NumberAnimation { duration: Theme.motionMs > 0 ? Theme.motionMs + lane.index * 45 : 0 } }
                    Rectangle {
                        width: lanes.head; height: 44; color: Theme.panel
                        Rectangle { width: 5; height: 44; color: lane.tone }
                        Text { x: 14; height: 44; verticalAlignment: Text.AlignVCenter; text: lane.modelData.id; color: lane.tone; font.family: panel.mono; font.pixelSize: 10 }
                        Text { x: 48; height: 44; verticalAlignment: Text.AlignVCenter; text: lane.modelData.label; color: Theme.text; font.family: Theme.font; font.pixelSize: 12; font.bold: true }
                        Rectangle { anchors.right: parent.right; width: 1; height: 44; color: Theme.border }
                    }
                    Item {
                        id: track
                        x: lanes.head; width: lane.trackWidth; height: 44
                        Repeater {
                            model: 8
                            delegate: Rectangle {
                                required property int index
                                x: lane.trackWidth / 8 * index; width: 1; height: 44
                                color: Theme.border; opacity: 0.5
                            }
                        }
                        // A setting this experience fixes says so instead of offering slots.
                        Rectangle {
                            visible: lane.fixed
                            x: 4; y: 9; width: lane.trackWidth - 8; height: 26; radius: 5
                            color: Theme.background; border.color: Theme.border; border.width: 1
                            Text { anchors.centerIn: parent; text: "Always teal in Studio"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        }
                        Repeater {
                            model: lane.fixed ? [] : lane.modelData.values
                            delegate: Rectangle {
                                id: slot
                                required property var modelData
                                required property int index
                                x: lane.slotWidth * index + 4; y: 9
                                width: lane.slotWidth - 8; height: 26; radius: 5
                                color: slotArea.containsMouse ? Theme.highlight : Theme.surface
                                border.color: slotArea.containsMouse ? lane.tone : Theme.border
                                border.width: 1
                                Text { anchors.centerIn: parent; text: Preferences.label(slot.modelData); color: Theme.text; font.family: Theme.font; font.pixelSize: 12 }
                                MouseArea {
                                    id: slotArea
                                    // The whole lane height is clickable, not only the slot.
                                    anchors { fill: parent; leftMargin: -4; rightMargin: -4; topMargin: -9; bottomMargin: -9 }
                                    hoverEnabled: true
                                    onClicked: panel.choose(lane.modelData, slot.modelData)
                                }
                            }
                        }
                        Rectangle {
                            visible: !lane.fixed
                            y: 9; height: 26; radius: 5
                            width: lane.slotWidth - 8
                            x: lane.at * lane.slotWidth + 4
                            color: lane.tone
                            opacity: panel.locked(lane.modelData) ? 0.45 : 1
                            Behavior on x { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutBack } }
                            Text { anchors.centerIn: parent; text: Preferences.label(panel.current(lane.modelData)); color: Theme.background; font.family: Theme.font; font.pixelSize: 12; font.bold: true }
                        }
                    }
                    Text {
                        x: sheet.width - lanes.out; width: lanes.out; height: 44
                        horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                        text: lane.fixed ? "Fixed" : (lane.at + 1) + "/" + lane.count
                        color: lane.tone; font.family: panel.mono; font.pixelSize: 12
                    }
                    Rectangle { x: sheet.width - lanes.out; width: 1; height: 44; color: Theme.border }
                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.surface }
                }
            }
            Text {
                x: 14; width: parent.width - 28; height: 40
                verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
                text: Preferences.error.length > 0 ? Preferences.error : "Click a name to choose it. Reduced motion lasts for this session. Esc closes."
                color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
            }
        }

        // One-shot playhead across the lanes when Studio's panel opens.
        Rectangle {
            id: playhead
            visible: Theme.studio
            y: 40; width: 2; height: 22 + panel.rows.length * 44
            x: lanes.head
            opacity: 0
            color: Theme.signature
        }
        SequentialAnimation {
            id: sweep
            PropertyAction { target: playhead; property: "opacity"; value: 1 }
            NumberAnimation { target: playhead; property: "x"; from: lanes.head; to: sheet.width - lanes.out; duration: 900; easing.type: Easing.InOutCubic }
            NumberAnimation { target: playhead; property: "opacity"; to: 0; duration: 150 }
        }
        // Drawn last so headers and footers cannot cover the outline or its corners.
        Rectangle { anchors.fill: parent; radius: parent.radius; color: "transparent"; border.color: Theme.border; border.width: 1 }
    }
}
