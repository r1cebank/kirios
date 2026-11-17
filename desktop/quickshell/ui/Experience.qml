pragma Singleton
import QtQuick

// Session-scoped experience selection. It is deliberately not persisted: the
// strict v1 preferences document gains no field until a migration is designed.
QtObject {
    readonly property var names: ["classic", "quiet", "studio"]
    property string name: "classic"
    property bool reducedMotion: false
    function set(value) {
        if (names.indexOf(value) < 0)
            return false;
        name = value;
        return true;
    }
    function next() {
        name = names[(names.indexOf(name) + 1) % names.length];
    }
}
