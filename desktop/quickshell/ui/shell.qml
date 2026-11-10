import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    id: root
    property bool launcherOpen: false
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
        query = "";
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
            color: "#1e1e2e"
            Image {
                anchors.fill: parent
                source: "assets/background.svg"
                fillMode: Image.PreserveAspectCrop
            }
            Column {
                anchors { left: parent.left; bottom: parent.bottom; margins: 44 }
                spacing: 8
                Text { text: "KiriOS"; color: "#cdd6f4"; font.family: "DejaVu Sans"; font.pixelSize: 38 }
                Text { text: "Super + Space  ·  Applications"; color: "#a6adc8"; font.family: "DejaVu Sans"; font.pixelSize: 14 }
            }
        }
    }

    Variants {
        model: Quickshell.screens
        delegate: PanelWindow {
            required property var modelData
            screen: modelData
            anchors { top: true; left: true; right: true }
            implicitHeight: 60
            exclusiveZone: 60
            WlrLayershell.namespace: "kirios-panel"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            color: "transparent"
            Rectangle {
                anchors { fill: parent; margins: 8 }
                radius: 12
                color: "#181825"
                border.color: "#45475a"
                RowLayout {
                    anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
                    spacing: 12
                    Text { text: "KiriOS"; color: "#cdd6f4"; font.family: "DejaVu Sans"; font.pixelSize: 15; font.bold: true }
                    ShellButton { text: "Applications"; onClicked: root.toggleLauncher() }
                    Item { Layout.fillWidth: true }
                    Text { text: "Kiri Desktop"; color: "#a6adc8"; font.family: "DejaVu Sans"; font.pixelSize: 13 }
                    Item { Layout.fillWidth: true }
                    Text { text: Qt.formatDateTime(clock.date, "ddd, MMM d  ·  hh:mm"); color: "#cdd6f4"; font.family: "DejaVu Sans"; font.pixelSize: 13 }
                    ShellButton { text: "Lock"; onClicked: Quickshell.execDetached(["loginctl", "lock-session"]) }
                }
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
            color: "#181825"
            radius: 16
            border.color: "#89b4fa"
            border.width: 2
            ColumnLayout {
                anchors { fill: parent; margins: 24 }
                spacing: 14
                RowLayout {
                    Text { text: "Applications"; color: "#cdd6f4"; font.family: "DejaVu Sans"; font.pixelSize: 22; font.bold: true }
                    Item { Layout.fillWidth: true }
                    ShellButton { text: "Close · Esc"; onClicked: root.launcherOpen = false }
                }
                TextField {
                    id: search
                    Layout.fillWidth: true
                    implicitHeight: 44
                    placeholderText: "Search installed applications"
                    Accessible.name: "Search installed applications"
                    font.family: "DejaVu Sans"
                    font.pixelSize: 15
                    color: "#cdd6f4"
                    placeholderTextColor: "#a6adc8"
                    leftPadding: 12
                    background: Rectangle { color: "#232334"; radius: 8; border.color: search.activeFocus ? "#89b4fa" : "#45475a" }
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
                        background: Rectangle { radius: 8; color: entryDelegate.highlighted || entryDelegate.hovered ? "#313244" : "transparent" }
                        contentItem: Column {
                            spacing: 5
                            Text { width: parent.width; text: entryDelegate.modelData.name; color: "#cdd6f4"; font.family: "DejaVu Sans"; font.pixelSize: 15; elide: Text.ElideRight }
                            Text { width: parent.width; text: entryDelegate.modelData.genericName || entryDelegate.modelData.comment || "Installed application"; color: "#a6adc8"; font.family: "DejaVu Sans"; font.pixelSize: 12; elide: Text.ElideRight }
                        }
                    }
                    Text { anchors.centerIn: parent; visible: results.count === 0; text: "No matching applications"; color: "#a6adc8"; font.family: "DejaVu Sans"; font.pixelSize: 14 }
                }
                Text { text: "↑ ↓  Select     Enter  Open     Esc  Close"; color: "#a6adc8"; font.family: "DejaVu Sans"; font.pixelSize: 12 }
            }
        }
    }
}
