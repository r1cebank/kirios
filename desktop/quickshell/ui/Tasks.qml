pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io

// The shell's view of the personal task list (ADR 0025). It never reads or
// writes the file itself: kirictl owns validation and atomic replacement.
QtObject {
    id: store
    property var items: []
    property string source: "missing"
    property string error: ""
    property bool dirty: false
    readonly property bool busy: writer.running
    readonly property string dataBase: Quickshell.env("XDG_DATA_HOME") || (Quickshell.env("HOME") + "/.local/share")
    readonly property string filePath: dataBase + "/kirios/tasks.jsonl"
    // A watcher created before the file exists never attaches. Point it at the
    // file only once kirictl reports that the file is there, so it is armed
    // against a real inode; "missing" is covered by the slow poll below.
    readonly property FileView watcher: FileView {
        path: store.source === "missing" || store.source === "unavailable" ? "" : store.filePath
        watchChanges: true
        preload: false
        printErrors: false
        onFileChanged: store.refresh()
    }
    function refresh() {
        dirty = true;
        refreshTimer.restart();
    }
    function accept(text, written) {
        try {
            const result = JSON.parse(text);
            if (result.ok) {
                items = result.data.tasks;
                source = result.data.source;
                error = source === "invalid" ? "The saved task file is invalid. It is shown as empty and left untouched." : "";
            } else if (written) {
                error = "Task was not saved: " + result.error.message;
            } else {
                items = [];
                source = "unavailable";
                error = "Tasks are unavailable. Check file ownership and permissions.";
            }
        } catch (_) {
            if (!written) {
                items = [];
                source = "unavailable";
            }
            error = written ? "Task was not saved. Check file access." : "Tasks could not be loaded.";
        }
    }
    // Every argument is its own element of the vector; a title is never a command.
    function run(args) {
        if (writer.running)
            return false;
        writer.command = ["@kirictl@", "tasks"].concat(args).concat(["--json"]);
        writer.running = true;
        return true;
    }
    function add(title, due) { return run(due ? ["add", title, "--due", due] : ["add", title]); }
    function setDone(id, done) { return run([done ? "done" : "undone", id]); }
    function remove(id) { return run(["remove", id]); }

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
    // The watcher cannot see a file whose directory does not exist yet, so
    // look again occasionally until the first task has been written.
    readonly property Timer missingPoll: Timer {
        interval: 15000
        repeat: true
        running: store.source === "missing"
        onTriggered: store.refresh()
    }
    readonly property Process reader: Process {
        command: ["@kirictl@", "tasks", "list", "--json"]
        stdout: StdioCollector { onStreamFinished: store.accept(text, false) }
    }
    readonly property Process writer: Process {
        stdout: StdioCollector { onStreamFinished: store.accept(text, true) }
    }
    Component.onCompleted: refresh()
}
