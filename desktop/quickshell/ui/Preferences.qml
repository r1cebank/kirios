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
    // Changes made while a write runs wait here, in order.
    property var queue: []
    readonly property bool busy: writer.running || queue.length > 0
    // The saved document was read and no newer read or write is outstanding.
    signal settled()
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
    // How a choice is named on screen: "Studio", "On", "Off".
    function label(value) {
        if (typeof value === "boolean")
            return value ? "On" : "Off";
        const name = String(value);
        return name.charAt(0).toUpperCase() + name.slice(1);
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
        if (!busy && !dirty)
            settled();
    }
    function set(field, value) {
        queue = queue.concat([[field, String(value)]]);
        writeNext();
    }
    function writeNext() {
        if (writer.running || queue.length === 0)
            return;
        const next = queue[0];
        writer.command = ["@kirictl@", "preferences", "set", next[0], next[1], "--json"];
        writer.running = true;
        queue = queue.slice(1);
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
            Qt.callLater(store.writeNext);
        }
    }
    Component.onCompleted: refresh()
}
