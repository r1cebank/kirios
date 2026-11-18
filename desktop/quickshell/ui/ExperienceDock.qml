import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland

// Studio: pads on a rail at the bottom. Quiet: a 40-unit rail on the left.
// Pinned entries are desktop IDs; launching stays on the UWSM path.
Scope {
    id: dock
    required property var shell
    readonly property var slots: [
        { kind: "cap" },
        { kind: "launcher", glyph: "grid", label: "Applications" },
        { kind: "sep" },
        { kind: "app", id: "foot", glyph: "term" },
        { kind: "app", id: "thunar", glyph: "folder" },
        { kind: "app", id: "firefox", glyph: "globe" },
        { kind: "sep" },
        { kind: "lock", glyph: "lock", label: "Lock" },
        { kind: "cap" }
    ]
    function entry(id) { return DesktopEntries.applications.values.find(e => e.id === id) || null; }
    function windows(id) { return ToplevelManager.toplevels.values.filter(t => (t.appId || "").toLowerCase() === id); }
    function focused(id) { const a = ToplevelManager.activeToplevel; return a !== null && (a.appId || "").toLowerCase() === id; }
    function workspaceOf(id) {
        const t = Hyprland.toplevels.values.find(t => t.wayland !== null && (t.wayland.appId || "").toLowerCase() === id);
        return t && t.workspace ? t.workspace.id : 0;
    }
    function activate(slot) {
        if (slot.kind === "launcher") shell.toggleLauncher();
        else if (slot.kind === "lock") Quickshell.execDetached(["loginctl", "lock-session"]);
        else if (slot.kind === "app") {
            const open = windows(slot.id);
            if (open.length > 0) open[0].activate();
            else shell.launch(entry(slot.id));
        }
    }
    function state() {
        const apps = slots.filter(s => s.kind === "app");
        return { pinned: apps.filter(s => entry(s.id) !== null).map(s => s.id), running: apps.filter(s => windows(s.id).length > 0).map(s => s.id), focused: apps.filter(s => focused(s.id)).map(s => s.id) };
    }

    Variants {
        model: Quickshell.screens
        delegate: PanelWindow {
            id: win
            required property var modelData
            property int hoveredIndex: -1
            readonly property int activeIndex: {
                for (let i = 0; i < dock.slots.length; i++)
                    if (dock.slots[i].kind === "app" && dock.focused(dock.slots[i].id)) return i;
                return -1;
            }
            readonly property Item hoveredPad: hoveredIndex >= 0 ? pads.itemAt(hoveredIndex) : null
            readonly property Item activePad: activeIndex >= 0 ? pads.itemAt(activeIndex) : null
            screen: modelData
            visible: !Theme.classic
            anchors { bottom: true; left: Theme.quiet; top: Theme.quiet }
            // The surface is larger than the rail so the hover lift and label
            // fit; the mask keeps input on the rail itself.
            implicitWidth: Theme.quiet ? 240 : body.width + 60
            implicitHeight: Theme.quiet ? 0 : 128
            exclusiveZone: Theme.quiet ? 40 : 84
            mask: Region { item: body }
            WlrLayershell.namespace: "kirios-dock"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            color: "transparent"

            Rectangle {
                id: body
                x: Theme.quiet ? 0 : 30
                y: Theme.quiet ? 0 : parent.height - 78
                width: Theme.quiet ? 40 : grid.width + 24
                height: Theme.quiet ? parent.height : 66
                radius: Theme.quiet ? 0 : 22
                color: Theme.quiet ? Theme.panel : Qt.alpha(Theme.panel, 0.94)
                border.color: Theme.border
                border.width: Theme.quiet ? 0 : 1
                Rectangle { visible: Theme.quiet; anchors.right: parent.right; width: 1; height: parent.height; color: Theme.border }
                // Studio rail line and the playhead that follows the focused app.
                Rectangle { visible: Theme.studio; x: 30; y: parent.height - 9; width: parent.width - 60; height: 1; color: Theme.border }
                Rectangle {
                    visible: Theme.studio
                    y: body.height - 11; height: 4; radius: 2; width: 28
                    color: Theme.signature
                    opacity: win.activePad ? 1 : 0
                    x: win.activePad ? grid.x + win.activePad.x + 9 : grid.x
                    Behavior on x { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutBack } }
                    Behavior on opacity { NumberAnimation { duration: Theme.motionMs > 0 ? 200 : 0 } }
                }
                Grid {
                    id: grid
                    x: Theme.quiet ? 0 : 12
                    y: Theme.quiet ? 0 : 7
                    columns: Theme.quiet ? 1 : dock.slots.length
                    spacing: Theme.quiet ? 0 : 7
                    verticalItemAlignment: Grid.AlignVCenter
                    Repeater {
                        id: pads
                        model: dock.slots
                        delegate: Item {
                            id: pad
                            required property var modelData
                            required property int index
                            readonly property string kind: modelData.kind
                            readonly property bool press: kind === "app" || kind === "launcher" || kind === "lock"
                            readonly property bool running: kind === "app" && dock.windows(modelData.id).length > 0
                            readonly property bool active: kind === "app" && dock.focused(modelData.id)
                            readonly property bool hot: win.hoveredIndex === index
                            readonly property string label: kind === "app" ? ((dock.entry(modelData.id) || {}).name || modelData.id) : (modelData.label || "")
                            visible: kind === "app" ? dock.entry(modelData.id) !== null : Theme.studio || press
                            width: press ? (Theme.quiet ? 40 : 46) : kind === "cap" ? 10 : 1
                            height: press ? (Theme.quiet ? 40 : 46) : kind === "cap" ? 30 : 26
                            Rectangle {
                                visible: !pad.press
                                anchors.fill: parent
                                radius: pad.kind === "cap" ? 4 : 0
                                color: pad.kind === "cap" ? Theme.background : Theme.border
                                border.width: pad.kind === "cap" ? 2 : 0
                                border.color: Theme.signature
                            }
                            Rectangle {
                                id: face
                                visible: pad.press
                                width: parent.width; height: parent.height
                                // Hovered pad lifts 7; its neighbours lift 2.
                                y: !Theme.studio ? 0 : pad.hot ? -7 : win.hoveredIndex >= 0 && Math.abs(win.hoveredIndex - pad.index) === 1 ? -2 : 0
                                Behavior on y { NumberAnimation { duration: Theme.motionMs > 0 ? 220 : 0; easing.type: Easing.OutBack } }
                                scale: padArea.pressed ? 0.93 : 1
                                Behavior on scale { NumberAnimation { duration: Theme.motionMs > 0 ? 120 : 0 } }
                                radius: Theme.quiet ? 0 : pad.kind === "launcher" ? 23 : 14
                                color: Theme.quiet ? (pad.hot ? Theme.text : pad.active ? Theme.surface : "transparent")
                                                   : (pad.kind === "launcher" ? Theme.accent : pad.hot ? Theme.highlight : Theme.surface)
                                border.width: Theme.studio ? 1.5 : 0
                                border.color: pad.hot ? Theme.accent : "transparent"
                                Behavior on color { ColorAnimation { duration: Theme.motionMs > 0 ? 160 : 0 } }
                                Glyph {
                                    anchors.centerIn: parent
                                    name: pad.modelData.glyph || "app"
                                    size: Theme.quiet ? 18 : 21
                                    color: Theme.quiet ? (pad.hot ? Theme.panel : Theme.text)
                                                       : (pad.kind === "launcher" ? Theme.background : pad.hot ? Theme.accent : Theme.text)
                                }
                                Rectangle { visible: Theme.quiet && pad.running; width: 2; height: parent.height; color: Theme.accent }
                                Rectangle { visible: Theme.quiet; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border; opacity: 0.15 }
                            }
                            Rectangle {
                                visible: Theme.studio && pad.running && !pad.active
                                x: parent.width / 2 - 3; y: parent.height + 3
                                width: 6; height: 6; radius: 3
                                color: Theme.accent
                            }
                            MouseArea {
                                id: padArea
                                enabled: pad.press
                                anchors.fill: parent
                                hoverEnabled: true
                                onEntered: win.hoveredIndex = pad.index
                                onExited: if (win.hoveredIndex === pad.index) win.hoveredIndex = -1
                                onClicked: dock.activate(pad.modelData)
                            }
                        }
                    }
                }
            }

            // One label follows the hovered pad: above it in Studio, beside it in Quiet.
            Rectangle {
                id: tip
                readonly property int space: win.hoveredPad && win.hoveredPad.kind === "app" ? dock.workspaceOf(win.hoveredPad.modelData.id) : 0
                opacity: win.hoveredPad ? 1 : 0
                Behavior on opacity { NumberAnimation { duration: Theme.motionMs > 0 ? 160 : 0 } }
                width: tipText.implicitWidth + 22
                height: Theme.quiet ? 24 : 28
                radius: Theme.quiet ? 0 : 10
                color: Theme.quiet ? Theme.text : Theme.surface
                border.width: Theme.quiet ? 0 : 1
                border.color: Theme.border
                x: !win.hoveredPad ? 0 : Theme.quiet ? 49 : body.x + grid.x + win.hoveredPad.x + win.hoveredPad.width / 2 - width / 2
                y: !win.hoveredPad ? 0 : Theme.quiet ? grid.y + win.hoveredPad.y + 8 : body.y - 40
                Text {
                    id: tipText
                    anchors.centerIn: parent
                    text: (win.hoveredPad ? win.hoveredPad.label : "") + (tip.space > 0 ? "  ·  ws " + tip.space : "")
                    color: Theme.quiet ? Theme.panel : Theme.text
                    font.family: Theme.font; font.pixelSize: 12; font.bold: Theme.studio
                }
            }
        }
    }
}
