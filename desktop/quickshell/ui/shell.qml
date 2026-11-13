import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    id: root
    property bool launcherOpen: false
    property bool appearanceOpen: false
    Welcome {
        id: welcome
        onAppearanceRequested: { root.launcherOpen = false; root.appearanceOpen = true; }
    }
    property string query: ""
    readonly property var applications: DesktopEntries.applications.values
        .slice().sort((a, b) => a.name.localeCompare(b.name))
    readonly property var matches: applications.filter(entry =>
        (entry.name + " " + entry.genericName + " " + entry.keywords.join(" "))
            .toLowerCase().includes(query.trim().toLowerCase()))
        .sort((a, b) => matchRank(a) - matchRank(b) || a.name.localeCompare(b.name))

    function matchRank(entry) {
        const term = query.trim().toLowerCase();
        const name = entry.name.toLowerCase();
        return name.startsWith(term) ? 0 : name.includes(term) ? 1 : 2;
    }

    function toggleLauncher() {
        welcome.opened = false;
        query = "";
        appearanceOpen = false;
        launcherOpen = !launcherOpen;
    }

    function launch(entry) {
        if (!entry)
            return;
        // An argument vector and a desktop ID, never an interpolated shell.
        // UWSM owns application lifetime independently of the shell service.
        Quickshell.execDetached(["uwsm", "app", "--", entry.id + ".desktop"]);
        launcherOpen = false;
    }

    IpcHandler {
        target: "launcher"
        function toggle(): void { root.toggleLauncher(); }
        function isOpen(): bool { return root.launcherOpen; }
    }

    IpcHandler {
        target: "appearance"
        function state(): string { return JSON.stringify({ preferences: Preferences.value, source: Preferences.source, accent: String(Theme.accent), open: root.appearanceOpen }); }
    }
    IpcHandler {
        target: "welcome"
        function state(): string { return JSON.stringify({ open: welcome.opened, source: welcome.stateSource, diagnostic: welcome.diagnostic, failed: welcome.diagnosticFailed }); }
    }

    SystemClock { id: clock; precision: SystemClock.Minutes }

    Variants {
        model: Quickshell.screens
        delegate: PanelWindow {
            required property var modelData
            screen: modelData
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Background
            WlrLayershell.namespace: "kirios-background"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            color: Theme.background
            Image {
                anchors.fill: parent
                source: "assets/background.svg"
                visible: Preferences.value.wallpaper === "geometry"
                fillMode: Image.PreserveAspectCrop
            }
            Column {
                visible: Preferences.value.desktopLabelVisible
                anchors { left: parent.left; bottom: parent.bottom; margins: 44 }
                spacing: 8
                Text { text: "KiriOS"; color: Theme.text; font.family: Theme.font; font.pixelSize: 38 }
                Text { text: "Super + Space  ·  Applications"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
            }
        }
    }

    Variants {
        model: Quickshell.screens
        delegate: PanelWindow {
            required property var modelData
            screen: modelData
            anchors { top: Preferences.value.panelPosition === "top"; bottom: Preferences.value.panelPosition === "bottom"; left: true; right: true }
            implicitHeight: 60
            exclusiveZone: 60
            WlrLayershell.namespace: "kirios-panel"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            color: "transparent"
            Rectangle {
                anchors { fill: parent; margins: 8 }
                radius: Theme.radius
                color: Theme.panel
                border.color: Theme.border
                RowLayout {
                    anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
                    spacing: Theme.spacing
                    Text { text: "KiriOS"; color: Theme.accent; font.family: Theme.font; font.pixelSize: 15; font.bold: true }
                    ShellButton { text: "Applications"; onClicked: root.toggleLauncher() }
                    ShellButton { text: "Welcome"; visible: welcome.enabledByDefault; onClicked: { root.launcherOpen = false; root.appearanceOpen = false; welcome.open(); } }
                    Text {
                        visible: Preferences.value.clockVisible && Preferences.value.clockPosition === "left"
                        text: Qt.formatDateTime(clock.date, "ddd, MMM d  ·  hh:mm")
                        color: Theme.text; font.family: Theme.font; font.pixelSize: 13
                    }
                    Item { Layout.fillWidth: true }
                    Text { text: "Kiri Desktop"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                    Item { Layout.fillWidth: true }
                    Text { visible: Preferences.value.clockVisible && Preferences.value.clockPosition === "right"; text: Qt.formatDateTime(clock.date, "ddd, MMM d  ·  hh:mm"); color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                    ShellButton { text: "Appearance"; onClicked: { welcome.opened = false; root.launcherOpen = false; root.appearanceOpen = !root.appearanceOpen; } }
                    ShellButton { text: "Lock"; onClicked: Quickshell.execDetached(["loginctl", "lock-session"]) }
                }
            }
        }
    }

    PanelWindow {
        visible: root.appearanceOpen
        anchors.top: true
        margins.top: 100
        implicitWidth: Math.min(580, screen.width - 32)
        implicitHeight: 520
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "kirios-appearance"
        WlrLayershell.keyboardFocus: root.appearanceOpen ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
        color: "transparent"
        Rectangle {
            anchors.fill: parent
            color: Theme.panel; radius: Theme.radius
            border.color: Theme.accent; border.width: 2
            focus: root.appearanceOpen
            Keys.onEscapePressed: root.appearanceOpen = false
            ColumnLayout {
                anchors { fill: parent; margins: 24 }
                spacing: Theme.spacing
                RowLayout {
                    Text { text: "Appearance"; color: Theme.text; font.family: Theme.font; font.pixelSize: 22; font.bold: true }
                    Item { Layout.fillWidth: true }
                    ShellButton { text: "Close · Esc"; onClicked: root.appearanceOpen = false }
                }
                Text { text: "Saved for this user. Changes apply immediately."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                Repeater {
                    model: [
                        { label: "Accent", field: "accent", values: ["blue", "teal", "amber"] },
                        { label: "Wallpaper", field: "wallpaper", values: ["geometry", "plain"] },
                        { label: "Clock visible", field: "clockVisible", values: [true, false] },
                        { label: "Clock position", field: "clockPosition", values: ["right", "left"] },
                        { label: "Panel position", field: "panelPosition", values: ["top", "bottom"] },
                        { label: "Desktop label", field: "desktopLabelVisible", values: [true, false] }
                    ]
                    delegate: RowLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        Text { text: modelData.label; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        Item { Layout.fillWidth: true }
                        ShellButton {
                            text: String(Preferences.value[modelData.field])
                            enabled: !Preferences.busy
                            onClicked: {
                                const options = modelData.values;
                                const index = options.indexOf(Preferences.value[modelData.field]);
                                Preferences.set(modelData.field, options[(index + 1) % options.length]);
                            }
                        }
                    }
                }
                Text {
                    Layout.fillWidth: true
                    text: Preferences.error
                    visible: text.length > 0
                    wrapMode: Text.WordWrap
                    color: Theme.accent; font.family: Theme.font; font.pixelSize: 12
                }
                Item { Layout.fillHeight: true }
            }
        }
    }

    PanelWindow {
        id: launcher
        visible: root.launcherOpen
        anchors.top: true
        margins.top: 100
        implicitWidth: Math.min(580, screen.width - 32)
        implicitHeight: Math.min(540, screen.height - 130)
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "kirios-launcher"
        WlrLayershell.keyboardFocus: root.launcherOpen ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
        color: "transparent"

        onVisibleChanged: {
            if (visible) {
                search.text = "";
                search.forceActiveFocus();
                results.currentIndex = 0;
            }
        }

        Rectangle {
            anchors.fill: parent
            Keys.onEscapePressed: root.launcherOpen = false
            color: Theme.panel
            radius: 16
            border.color: Theme.accent
            border.width: 2
            ColumnLayout {
                anchors { fill: parent; margins: 24 }
                spacing: 14
                RowLayout {
                    Text { text: "Applications"; color: Theme.text; font.family: Theme.font; font.pixelSize: 22; font.bold: true }
                    Item { Layout.fillWidth: true }
                    ShellButton { text: "Close · Esc"; onClicked: root.launcherOpen = false }
                }
                TextField {
                    id: search
                    Layout.fillWidth: true
                    implicitHeight: 44
                    placeholderText: "Search installed applications"
                    Accessible.name: "Search installed applications"
                    font.family: Theme.font
                    font.pixelSize: 15
                    color: Theme.text
                    placeholderTextColor: Theme.muted
                    leftPadding: 12
                    background: Rectangle { color: Theme.surface; radius: 8; border.color: search.activeFocus ? Theme.accent : Theme.border }
                    onTextChanged: { root.query = text; results.currentIndex = 0; }
                    Keys.onEscapePressed: root.launcherOpen = false
                    Keys.onDownPressed: results.currentIndex = Math.min(results.count - 1, results.currentIndex + 1)
                    Keys.onUpPressed: results.currentIndex = Math.max(0, results.currentIndex - 1)
                    onAccepted: root.launch(root.matches[results.currentIndex])
                }
                ListView {
                    id: results
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 4
                    model: root.matches
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { }
                    delegate: ItemDelegate {
                        id: entryDelegate
                        required property var modelData
                        required property int index
                        width: results.width
                        height: 58
                        hoverEnabled: true
                        highlighted: results.currentIndex === index
                        Accessible.name: modelData.name
                        onClicked: root.launch(modelData)
                        background: Rectangle { radius: 8; color: entryDelegate.highlighted || entryDelegate.hovered ? Theme.highlight : "transparent" }
                        contentItem: Column {
                            spacing: 5
                            Text { width: parent.width; text: entryDelegate.modelData.name; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; elide: Text.ElideRight }
                            Text { width: parent.width; text: entryDelegate.modelData.genericName || entryDelegate.modelData.comment || "Installed application"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; elide: Text.ElideRight }
                        }
                    }
                    Text { anchors.centerIn: parent; visible: results.count === 0; text: "No matching applications"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                }
                Text { text: "↑ ↓  Select     Enter  Open     Esc  Close"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            }
        }
    }
}
