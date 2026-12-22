pragma Singleton
import QtQuick

// The experience on screen. The saved choice lives in the user's preferences
// (ADR 0027) and shell.qml applies it; reduced motion lasts for the session.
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
}
