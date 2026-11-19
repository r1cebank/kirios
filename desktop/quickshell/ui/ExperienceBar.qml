import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland

// Quiet: a 40-unit square bar on the grid. Studio: a floating strip whose
// workspaces are drawn as measures. Geometry on the right is fixed so real
// pointer tests can address the controls.
Scope {
    id: bar
    required property var shell
    readonly property string mono: "DejaVu Sans Mono"
    readonly property string title: Hyprland.activeToplevel ? Hyprland.activeToplevel.title : "Desktop"
    function isActive(n) { return Hyprland.focusedWorkspace !== null && Hyprland.focusedWorkspace.id === n; }
    function occupied(n) { return Hyprland.workspaces.values.some(w => w.id === n && w.toplevels.values.length > 0); }
    function go(n) { Hyprland.dispatch("workspace " + n); }
    function lock() { Quickshell.execDetached(["loginctl", "lock-session"]); }

    SystemClock { id: clock; precision: SystemClock.Minutes }

    Variants {
        model: Quickshell.screens
        delegate: PanelWindow {
            required property var modelData
            screen: modelData
            visible: !Theme.classic
            anchors { top: true; left: true; right: true }
            implicitHeight: Theme.studio ? 56 : 40
            exclusiveZone: Theme.studio ? 56 : 40
            WlrLayershell.namespace: "kirios-bar"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            color: "transparent"

            Rectangle {
                visible: Theme.quiet
                anchors.fill: parent
                color: Theme.panel
                Row {
                    Repeater {
                        model: 4
                        delegate: Rectangle {
                            id: cell
                            required property int index
                            readonly property int n: index + 1
                            readonly property bool on: bar.isActive(n)
                            width: 40; height: 40
                            color: on ? Theme.accent : cellArea.containsMouse ? Theme.highlight : "transparent"
                            Behavior on color { ColorAnimation { duration: Theme.motionMs } }
                            Text { anchors.centerIn: parent; text: cell.n; color: cell.on ? Theme.panel : Theme.text; font.family: bar.mono; font.pixelSize: 13 }
                            Rectangle { visible: bar.occupied(cell.n); x: 31; y: 31; width: 4; height: 4; color: cell.on ? Theme.panel : Theme.text }
                            Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Theme.border; opacity: 0.15 }
                            MouseArea { id: cellArea; anchors.fill: parent; hoverEnabled: true; onClicked: bar.go(cell.n) }
                        }
                    }
                }
                Text {
                    anchors.centerIn: parent
                    width: Math.min(implicitWidth, 420)
                    elide: Text.ElideRight
                    text: bar.title
                    color: Theme.text; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.Medium
                }
                Row {
                    anchors.right: parent.right
                    Repeater {
                        model: [
                            { label: "Alerts", width: 72, action: "alerts" },
                            { label: "Controls", width: 96, action: "controls" },
                            { label: "Lock", width: 64, action: "lock" },
                            { label: "", width: 72, action: "" }
                        ]
                        delegate: Rectangle {
                            id: item
                            required property var modelData
                            readonly property bool on: (modelData.action === "controls" && bar.shell.appearanceOpen) || (modelData.action === "alerts" && bar.shell.notificationsOpen)
                            readonly property bool hot: itemArea.containsMouse && modelData.action !== ""
                            width: modelData.width; height: 40
                            color: on ? Theme.accent : hot ? Theme.text : "transparent"
                            Rectangle { width: 1; height: parent.height; color: Theme.border; opacity: 0.15 }
                            Text {
                                anchors.centerIn: parent
                                text: item.modelData.action === "" ? Qt.formatDateTime(clock.date, "hh:mm") : item.modelData.action === "alerts" ? "Alerts " + bar.shell.notificationCount : item.modelData.label
                                color: item.on || item.hot ? Theme.panel : Theme.text
                                font.family: item.modelData.action === "" ? bar.mono : Theme.font; font.pixelSize: 13
                            }
                            MouseArea {
                                id: itemArea
                                anchors.fill: parent; hoverEnabled: true
                                onClicked: {
                                    if (item.modelData.action === "controls") bar.shell.toggleAppearance();
                                    else if (item.modelData.action === "alerts") bar.shell.toggleNotifications();
                                    else if (item.modelData.action === "lock") bar.lock();
                                }
                            }
                        }
                    }
                }
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
            }

            Rectangle {
                visible: Theme.studio
                x: 12; y: 10
                width: parent.width - 24; height: 40
                radius: 20
                color: Qt.alpha(Theme.panel, 0.92)
                border.color: Theme.border
                Text { x: 14; width: 64; height: 40; verticalAlignment: Text.AlignVCenter; text: "KiriOS"; color: Theme.accent; font.family: Theme.font; font.pixelSize: 14; font.bold: true }
                Row {
                    x: 90; y: 7
                    Repeater {
                        model: 4
                        delegate: Rectangle {
                            id: measure
                            required property int index
                            readonly property int n: index + 1
                            readonly property bool on: bar.isActive(n)
                            width: 46; height: 26
                            color: measureArea.containsMouse ? Theme.highlight : Theme.background
                            border.color: Theme.border
                            Text { x: 5; y: 1; text: measure.n; color: measure.on ? Theme.text : Theme.muted; font.family: bar.mono; font.pixelSize: 10 }
                            // The note block grows to fill the active measure.
                            Rectangle {
                                x: 4; y: 15; height: 7; radius: 2
                                color: Theme.accent
                                opacity: measure.on ? 1 : 0.45
                                width: measure.on ? 38 : bar.occupied(measure.n) ? 13 : 0
                                Behavior on width { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutBack } }
                            }
                            Rectangle { visible: measure.on; width: 2; height: parent.height; color: Theme.signature }
                            MouseArea { id: measureArea; anchors.fill: parent; hoverEnabled: true; onClicked: bar.go(measure.n) }
                        }
                    }
                }
                Text {
                    anchors.centerIn: parent
                    width: Math.min(implicitWidth, 380)
                    elide: Text.ElideRight
                    text: bar.title
                    color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; font.bold: true
                }
                Row {
                    anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    spacing: 6
                    Repeater {
                        model: [
                            { label: "Alerts", width: 72, action: "alerts" },
                            { label: "Controls", width: 96, action: "controls" },
                            { label: "Lock", width: 56, action: "lock" },
                            { label: "", width: 64, action: "" }
                        ]
                        delegate: Rectangle {
                            id: chip
                            required property var modelData
                            readonly property bool on: (modelData.action === "controls" && bar.shell.appearanceOpen) || (modelData.action === "alerts" && bar.shell.notificationsOpen)
                            width: modelData.width; height: 28; radius: 14
                            color: modelData.action === "" ? "transparent" : on ? Theme.accent : Theme.surface
                            scale: chipArea.containsMouse && modelData.action !== "" ? 1.06 : 1
                            Behavior on scale { NumberAnimation { duration: Theme.motionMs > 0 ? 200 : 0; easing.type: Easing.OutBack } }
                            Behavior on color { ColorAnimation { duration: Theme.motionMs } }
                            Text {
                                anchors.centerIn: parent
                                text: chip.modelData.action === "" ? Qt.formatDateTime(clock.date, "hh:mm") : chip.modelData.action === "alerts" ? "Alerts " + bar.shell.notificationCount : chip.modelData.label
                                color: chip.on ? Theme.background : Theme.text
                                font.family: Theme.font; font.pixelSize: chip.modelData.action === "" ? 14 : 12; font.bold: true
                            }
                            MouseArea {
                                id: chipArea
                                anchors.fill: parent; hoverEnabled: true
                                onClicked: {
                                    if (chip.modelData.action === "controls") bar.shell.toggleAppearance();
                                    else if (chip.modelData.action === "alerts") bar.shell.toggleNotifications();
                                    else if (chip.modelData.action === "lock") bar.lock();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
