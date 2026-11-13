import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

PanelWindow {
    id: welcome
    property bool enabledByDefault: JSON.parse(settingsFile.text()).welcomeEnabled
    property bool opened: false
    property string stateSource: "loading"
    property string message: ""
    property var diagnostic: null
    property bool diagnosticFailed: false
    signal appearanceRequested()
    visible: opened
    anchors.top: true
    margins.top: 70
    implicitWidth: Math.min(680, screen.width - 32)
    implicitHeight: 640
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kirios-welcome"
    WlrLayershell.keyboardFocus: opened ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    color: "transparent"

    FileView { id: settingsFile; path: Qt.resolvedUrl("settings.json"); blockLoading: true }
    function open() {
        opened = true;
        refresh();
    }
    function refresh() {
        if (!doctor.running) {
            diagnosticFailed = false;
            doctor.running = true;
        }
    }
    function dismiss(reason) {
        if (save.running)
            return;
        save.command = ["@kirictl@", "welcome", "dismiss", reason, "--json"];
        save.running = true;
    }
    Component.onCompleted: if (enabledByDefault) receipt.running = true
    Process {
        id: receipt
        command: ["@kirictl@", "welcome", "get", "--json"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const result = JSON.parse(text);
                    if (result.ok) {
                        welcome.stateSource = result.data.source;
                        if (result.data.pending) {
                            if (result.data.source === "invalid")
                                welcome.message = "Saved Welcome state is invalid and has been preserved. You can close this window and continue.";
                            welcome.open();
                        }
                    } else {
                        welcome.stateSource = "unavailable";
                        welcome.message = "Welcome state is unavailable. You can close this window and continue.";
                        welcome.open();
                    }
                } catch (_) {
                    welcome.stateSource = "unavailable";
                    welcome.message = "Welcome state could not be read. You can close this window and continue.";
                    welcome.open();
                }
            }
        }
    }
    Process {
        id: doctor
        command: ["@kirictl@", "doctor", "--json"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const result = JSON.parse(text);
                    if (result.ok)
                        welcome.diagnostic = result.data;
                    else
                        welcome.diagnosticFailed = true;
                } catch (_) { welcome.diagnosticFailed = true; }
            }
        }
    }
    Process {
        id: save
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const result = JSON.parse(text);
                    if (result.ok) {
                        welcome.stateSource = result.data.source;
                        welcome.message = "";
                        welcome.opened = false;
                    } else {
                        welcome.message = "Dismissal was not saved. Existing state is preserved; close this window to continue this session.";
                    }
                } catch (_) { welcome.message = "Dismissal could not be saved. Close this window to continue this session."; }
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.panel; radius: Theme.radius
        border.color: Theme.accent; border.width: 2
        focus: welcome.opened
        Keys.onEscapePressed: welcome.opened = false
        ColumnLayout {
            anchors { fill: parent; margins: 24 }
            spacing: 12
            RowLayout {
                Text { text: "Welcome to KiriOS"; color: Theme.text; font.family: Theme.font; font.pixelSize: 24; font.bold: true }
                Item { Layout.fillWidth: true }
                ShellButton { text: "Close · Esc"; onClicked: welcome.opened = false }
            }
            Text {
                Layout.fillWidth: true
                text: "Your desktop is ready to explore. You can finish or skip while offline."
                wrapMode: Text.WordWrap; color: Theme.text; font.family: Theme.font; font.pixelSize: 14
            }
            Text {
                Layout.fillWidth: true
                text: "Super + Space: applications  ·  Super + Enter: terminal\nSuper + L: lock  ·  Ctrl + Alt + F2: recovery console"
                wrapMode: Text.WordWrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
            }
            RowLayout {
                ShellButton { text: "Appearance"; onClicked: { welcome.opened = false; welcome.appearanceRequested(); } }
                ShellButton { text: doctor.running ? "Checking…" : "Refresh diagnostics"; enabled: !doctor.running; onClicked: welcome.refresh() }
            }
            Text { text: "Local diagnostics"; color: Theme.text; font.family: Theme.font; font.pixelSize: 18; font.bold: true }
            Text {
                Layout.fillWidth: true
                text: welcome.diagnosticFailed ? "Diagnostics unavailable. You can still finish or skip." : "Local observations only. Internet access and physical hardware are not tested."
                wrapMode: Text.WordWrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                Repeater {
                    model: welcome.diagnostic ? welcome.diagnostic.checks : []
                    delegate: RowLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        Text { text: modelData.id; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                        Item { Layout.fillWidth: true }
                        Text { text: modelData.status === "pass" ? "Observed" : "Needs review"; color: modelData.status === "pass" ? Theme.text : Theme.accent; font.family: Theme.font; font.pixelSize: 13 }
                    }
                }
            }
            Text {
                Layout.fillWidth: true
                visible: welcome.diagnostic && welcome.diagnostic.observed.network !== "connected-local"
                text: "Offline or network state unavailable. Nothing here requires a connection."
                wrapMode: Text.WordWrap; color: Theme.accent; font.family: Theme.font; font.pixelSize: 12
            }
            Item { Layout.fillHeight: true }
            Text { Layout.fillWidth: true; text: welcome.message; visible: text.length > 0; wrapMode: Text.WordWrap; color: Theme.accent; font.family: Theme.font; font.pixelSize: 12 }
            RowLayout {
                Layout.fillWidth: true
                ShellButton { text: "Skip setup"; enabled: !save.running; onClicked: welcome.dismiss("skipped") }
                Item { Layout.fillWidth: true }
                ShellButton { text: "Finish"; enabled: !save.running; onClicked: welcome.dismiss("completed") }
            }
        }
    }
}
