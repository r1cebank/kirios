pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io

QtObject {
    id: store
    readonly property var defaults: JSON.parse(defaultsFile.text())
    property var value: defaults
    property string source: "defaults-missing"
    property string error: ""
    property bool dirty: false
    readonly property bool busy: writer.running
    readonly property string configBase: Quickshell.env("XDG_CONFIG_HOME") || (Quickshell.env("HOME") + "/.config")
    readonly property FileView defaultsFile: FileView {
        path: Qt.resolvedUrl("defaults.json")
        blockLoading: true
    }
    // FileView watches the file AND its directory and reattaches after rename.
    // Never parse its untrusted contents in QML; Rust owns schema validation.
    readonly property FileView watcher: FileView {
        path: store.configBase + "/kirios/preferences.json"
        watchChanges: true
        preload: false
        printErrors: false
        onFileChanged: store.refresh()
    }
    function refresh() {
        dirty = true;
        refreshTimer.restart();
    }
    function accept(text) {
        try {
            const result = JSON.parse(text);
            if (result.ok) {
                value = result.data.preferences;
                source = result.data.source;
                error = source === "defaults-invalid" ? "Saved preferences are invalid. Safe defaults are active; repair the file to save changes." : "";
            } else {
                value = defaults;
                source = "defaults-unavailable";
                error = "Preferences are unavailable. Check file ownership and permissions.";
            }
        } catch (_) {
            value = defaults;
            source = "defaults-unavailable";
            error = "Preferences could not be loaded. Safe defaults are active.";
        }
    }
    function set(field, value) {
        if (writer.running)
            return;
        writer.command = ["@kirictl@", "preferences", "set", field, String(value), "--json"];
        writer.running = true;
    }
    readonly property Timer refreshTimer: Timer {
        interval: 80
        onTriggered: {
            if (reader.running) {
                store.refreshTimer.restart();
            } else if (store.dirty) {
                store.dirty = false;
                reader.running = true;
            }
        }
    }
    readonly property Process reader: Process {
        command: ["@kirictl@", "preferences", "get", "--json"]
        stdout: StdioCollector { onStreamFinished: store.accept(text) }
    }
    readonly property Process writer: Process {
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const result = JSON.parse(text);
                    if (!result.ok)
                        store.error = "Change was not saved: " + result.error.message;
                } catch (_) {
                    store.error = "Change was not saved. Check file access.";
                }
            }
        }
        onExited: (exitCode, exitStatus) => {
            if (exitCode === 0)
                store.refresh();
        }
    }
    Component.onCompleted: refresh()
}
