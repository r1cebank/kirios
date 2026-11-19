import QtQuick
import Quickshell
import Quickshell.Wayland

// Closes a popup when the pointer clicks anywhere outside it. While the popup
// is open, a transparent surface covers every screen on the top layer, above
// windows, the bar and the dock, and below the popups on the overlay layer. A
// click on it only dismisses the popup; it is not passed on, as with a menu.
// It never takes keyboard focus, so the popup keeps Escape and typing.
//
// Popups must ask for on-demand keyboard focus, not exclusive: while a layer
// surface holds exclusive focus, Hyprland sends every pointer event to it, so
// no click outside the popup would ever reach this surface.
Scope {
    id: outside
    required property bool open
    signal dismissed()

    Variants {
        model: Quickshell.screens
        PanelWindow {
            required property var modelData
            screen: modelData
            visible: outside.open
            color: "transparent"
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Top
            WlrLayershell.namespace: "kirios-dismiss"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onPressed: outside.dismissed()
            }
        }
    }
}
