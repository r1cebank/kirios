import QtQuick
import QtQuick.Shapes
import Quickshell
import Quickshell.Wayland

// Desktop clock and today's tasks for Quiet and Studio, on the bottom layer.
// Studio draws the day from 08 to 22 as an arrangement with a task lane;
// Quiet lists an agenda. Tasks come from kirictl (ADR 0025). No calendar
// source exists yet, and the widget says so instead of inventing events.
Scope {
    id: today
    required property var shell
    readonly property string mono: "DejaVu Sans Mono"
    readonly property int dayStart: 8
    readonly property int dayEnd: 22
    readonly property string date: Qt.formatDateTime(clock.date, "yyyy-MM-dd")
    readonly property real hourNow: clock.date.getHours() + clock.date.getMinutes() / 60
    function hourOf(task) { return task.due && task.due.length === 16 ? parseInt(task.due.slice(11, 13)) + parseInt(task.due.slice(14, 16)) / 60 : -1; }
    function isToday(task) { return task.due !== null && task.due.slice(0, 10) === date; }
    function dueText(task) {
        if (task.due === null) return "";
        if (isToday(task)) return task.due.length === 16 ? task.due.slice(11) : "today";
        return task.due.slice(5, 10);
    }
    function place(hour) { return Math.max(0, Math.min(1, (hour - dayStart) / (dayEnd - dayStart))); }
    // Open tasks first: today's by time, then other dated, then undated; finished last.
    readonly property var ordered: Tasks.items.slice().sort((a, b) => {
        const rank = t => t.done ? 3 : isToday(t) ? 0 : t.due !== null ? 1 : 2;
        return rank(a) - rank(b) || String(a.due || "").localeCompare(String(b.due || "")) || a.created.localeCompare(b.created);
    })
    readonly property var openTasks: ordered.filter(t => !t.done)
    readonly property var timed: Tasks.items.filter(t => isToday(t) && hourOf(t) >= 0)
    readonly property var nextUp: openTasks.find(t => isToday(t) && hourOf(t) >= hourNow) || null
    function until(task) {
        const minutes = Math.round((hourOf(task) - hourNow) * 60);
        return minutes >= 60 ? "in " + Math.floor(minutes / 60) + " h " + String(minutes % 60).padStart(2, "0") + " min" : "in " + minutes + " min";
    }
    // "17:00 Back up project" sets a due time today; anything else is a title.
    function submit(text) {
        const value = text.trim();
        if (value.length === 0) return false;
        const timed = value.match(/^([01]?\d|2[0-3]):([0-5]\d)\s+(.+)$/);
        if (timed)
            return Tasks.add(timed[3], date + "T" + timed[1].padStart(2, "0") + ":" + timed[2]);
        return Tasks.add(value, null);
    }
    function state() {
        return { source: Tasks.source, count: Tasks.items.length, open: openTasks.length, error: Tasks.error,
                 items: ordered.map(t => ({ id: t.id, title: t.title, due: t.due, done: t.done })) };
    }

    SystemClock { id: clock; precision: SystemClock.Minutes }

    Variants {
        model: Quickshell.screens
        delegate: PanelWindow {
            required property var modelData
            screen: modelData
            visible: !Theme.classic
            anchors { top: true; left: true }
            margins { top: 120; left: Theme.studio ? 72 : 120 }
            implicitWidth: Theme.studio ? 560 : 400
            implicitHeight: Theme.studio ? 500 : 560
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Bottom
            WlrLayershell.namespace: "kirios-today"
            // Keyboard only when the user clicks the add field.
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.OnDemand
            color: "transparent"

            // ================= Quiet =================
            Item {
                visible: Theme.quiet
                anchors.fill: parent
                Text { y: -8; text: Qt.formatDateTime(clock.date, "hh:mm"); color: Theme.text; font.family: Theme.font; font.pixelSize: 112; font.weight: Font.Light }
                Text { y: 120; height: 40; verticalAlignment: Text.AlignVCenter; text: Qt.formatDateTime(clock.date, "dddd d MMMM").toUpperCase(); color: Theme.muted; font.family: today.mono; font.pixelSize: 12; font.letterSpacing: 1.2 }
                Column {
                    y: 160; width: 320
                    Item {
                        width: 320; height: 40
                        Rectangle { width: parent.width; height: 1; color: Theme.border }
                        Text { height: 40; verticalAlignment: Text.AlignVCenter; text: "TODAY"; color: Theme.muted; font.family: today.mono; font.pixelSize: 10; font.letterSpacing: 1 }
                        Text { anchors.right: parent.right; height: 40; verticalAlignment: Text.AlignVCenter; text: today.openTasks.length + " OPEN"; color: Theme.muted; font.family: today.mono; font.pixelSize: 10; font.letterSpacing: 1 }
                    }
                    Rectangle {
                        width: 320; height: 40
                        color: Theme.panel
                        border.color: quietAdd.activeFocus ? Theme.accent : Theme.border
                        TextInput {
                            id: quietAdd
                            anchors { fill: parent; leftMargin: 12; rightMargin: 12 }
                            verticalAlignment: TextInput.AlignVCenter
                            clip: true
                            color: Theme.text; font.family: Theme.font; font.pixelSize: 13
                            maximumLength: 200
                            Accessible.name: "Add a task"
                            onAccepted: { if (today.submit(text)) text = ""; }
                            Keys.onEscapePressed: { text = ""; focus = false; }
                            Text { height: parent.height; verticalAlignment: Text.AlignVCenter; visible: quietAdd.text.length === 0; text: "Add a task  ·  17:00 Title sets a time"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        }
                    }
                    Repeater {
                        model: Theme.quiet ? today.ordered.slice(0, 8) : []
                        delegate: Rectangle {
                            id: qtask
                            required property var modelData
                            width: 320; height: 40
                            color: qtaskArea.containsMouse ? Theme.panel : "transparent"
                            Rectangle { x: 14; y: 14; width: 12; height: 12; color: qtask.modelData.done ? Theme.text : "transparent"; border.color: Theme.border; border.width: 1.5 }
                            Text { x: 40; width: 200; height: 40; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight; text: qtask.modelData.title; color: qtask.modelData.done ? Theme.muted : Theme.text; font.family: Theme.font; font.pixelSize: 13; font.strikeout: qtask.modelData.done }
                            Text { anchors { right: parent.right; rightMargin: 12 } height: 40; verticalAlignment: Text.AlignVCenter; text: today.dueText(qtask.modelData); color: Theme.muted; font.family: today.mono; font.pixelSize: 12 }
                            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border; opacity: 0.15 }
                            MouseArea { id: qtaskArea; anchors.fill: parent; hoverEnabled: true; onClicked: Tasks.setDone(qtask.modelData.id, !qtask.modelData.done) }
                        }
                    }
                    Text {
                        width: 320; height: 40; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
                        text: Tasks.error.length > 0 ? Tasks.error : Tasks.items.length === 0 ? "No tasks. No calendar source is configured." : Tasks.items.length > 8 ? (Tasks.items.length - 8) + " more in kirictl tasks list" : "No calendar source is configured."
                        color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
                    }
                }
            }

            // ================= Studio =================
            Item {
                visible: Theme.studio
                anchors.fill: parent
                Shape {
                    width: 56; height: 140
                    ShapePath { strokeWidth: 0; strokeColor: "transparent"; fillColor: Qt.darker(Theme.accent, 1.25); PathSvg { path: "M16 0h24l6 18-9 14H19L10 18z" } }
                    ShapePath { strokeWidth: 0; strokeColor: "transparent"; fillColor: Theme.accent; PathSvg { path: "M19 34h18l13 76-22 30L6 110z" } }
                    ShapePath { strokeWidth: 1.5; strokeColor: Theme.signature; fillColor: Theme.background; PathSvg { path: "M12 74h32v6H12z" } }
                }
                Row {
                    x: 78; y: -8
                    Text { text: Qt.formatDateTime(clock.date, "hh:mm").slice(0, 1); color: Theme.accent; font.family: Theme.font; font.pixelSize: 104; font.bold: true }
                    Text { text: Qt.formatDateTime(clock.date, "hh:mm").slice(1); color: Theme.text; font.family: Theme.font; font.pixelSize: 104; font.bold: true }
                }
                Row {
                    x: 80; y: 118
                    spacing: 8
                    Text { text: Qt.formatDateTime(clock.date, "dddd"); color: Theme.signature; font.family: Theme.font; font.pixelSize: 16; font.bold: true }
                    Text { text: "·  " + Qt.formatDateTime(clock.date, "d MMMM"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 16; font.bold: true }
                }

                Rectangle {
                    id: card
                    y: 172; width: 540; height: column.height
                    radius: 18
                    clip: true
                    color: Qt.alpha(Theme.background, 0.9)
                    readonly property int head: 84
                    readonly property real track: width - head
                    Column {
                        id: column
                        width: parent.width
                        Rectangle {
                            width: parent.width; height: 28; color: Theme.panel
                            topLeftRadius: card.radius
                            topRightRadius: card.radius
                            Text { x: 12; height: 28; verticalAlignment: Text.AlignVCenter; text: "TODAY"; color: Theme.accent; font.family: today.mono; font.pixelSize: 10 }
                            Text { x: 62; height: 28; verticalAlignment: Text.AlignVCenter; text: today.openTasks.length === 1 ? "1 task open" : today.openTasks.length + " tasks open"; color: Theme.muted; font.family: today.mono; font.pixelSize: 10 }
                            Text { anchors { right: parent.right; rightMargin: 12 } height: 28; verticalAlignment: Text.AlignVCenter; text: "kirictl tasks"; color: Theme.muted; font.family: today.mono; font.pixelSize: 10 }
                            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
                        }
                        Rectangle {
                            width: parent.width; height: 22; color: Theme.panel
                            Repeater {
                                model: 7
                                delegate: Item {
                                    required property int index
                                    x: card.head + card.track / 7 * index; height: 22
                                    Rectangle { width: 1; height: 22; color: Theme.border }
                                    Text { x: 5; height: 22; verticalAlignment: Text.AlignVCenter; text: String(today.dayStart + index * 2).padStart(2, "0"); color: Theme.muted; font.family: today.mono; font.pixelSize: 10 }
                                }
                            }
                            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
                        }
                        Item {
                            width: parent.width; height: 60
                            // Calendar lane: the designed unavailable state.
                            Rectangle { width: card.head; height: 30; color: Theme.panel
                                Rectangle { width: 5; height: 30; color: Theme.muted }
                                Text { x: 14; height: 30; verticalAlignment: Text.AlignVCenter; text: "Calendar"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.bold: true } }
                            Text { x: card.head + 10; height: 30; verticalAlignment: Text.AlignVCenter; text: "No calendar source configured"; color: Theme.muted; font.family: today.mono; font.pixelSize: 10 }
                            Rectangle { y: 29; width: parent.width; height: 1; color: Theme.surface }
                            // Task lane: a keyframe per task due today.
                            Rectangle { y: 30; width: card.head; height: 30; color: Theme.panel
                                Rectangle { width: 5; height: 30; color: Theme.palette.accents.amber }
                                Text { x: 14; height: 30; verticalAlignment: Text.AlignVCenter; text: "Tasks"; color: Theme.text; font.family: Theme.font; font.pixelSize: 12; font.bold: true } }
                            Repeater {
                                model: 7
                                delegate: Rectangle { required property int index; x: card.head + card.track / 7 * index; width: 1; height: 60; color: Theme.border; opacity: 0.5 }
                            }
                            Repeater {
                                model: Theme.studio ? today.timed : []
                                delegate: Item {
                                    id: key
                                    required property var modelData
                                    x: card.head + card.track * today.place(today.hourOf(modelData)) - 12
                                    y: 33; width: 24; height: 24
                                    Rectangle {
                                        anchors.centerIn: parent
                                        width: 14; height: 14; radius: 2; rotation: 45
                                        color: key.modelData.done ? "transparent" : Theme.palette.accents.amber
                                        border.width: 2; border.color: Theme.palette.accents.amber
                                        scale: keyArea.containsMouse ? 1.25 : 1
                                        Behavior on scale { NumberAnimation { duration: Theme.motionMs > 0 ? 160 : 0; easing.type: Easing.OutBack } }
                                    }
                                    MouseArea { id: keyArea; anchors.fill: parent; hoverEnabled: true; onClicked: Tasks.setDone(key.modelData.id, !key.modelData.done) }
                                }
                            }
                            Rectangle {
                                visible: today.hourNow >= today.dayStart && today.hourNow <= today.dayEnd
                                x: card.head + card.track * today.place(today.hourNow) - 1
                                width: 2; height: 60; color: Theme.signature
                            }
                            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
                        }
                        Item {
                            width: parent.width; height: 44
                            Rectangle {
                                x: 12; y: 6; width: parent.width - 24; height: 32; radius: 16
                                color: Theme.panel
                                border.width: 1.5
                                border.color: studioAdd.activeFocus ? Theme.accent : Theme.border
                                TextInput {
                                    id: studioAdd
                                    anchors { fill: parent; leftMargin: 14; rightMargin: 14 }
                                    verticalAlignment: TextInput.AlignVCenter
                                    clip: true
                                    color: Theme.text; font.family: Theme.font; font.pixelSize: 13
                                    maximumLength: 200
                                    Accessible.name: "Add a task"
                                    onAccepted: { if (today.submit(text)) text = ""; }
                                    Keys.onEscapePressed: { text = ""; focus = false; }
                                    Text { height: parent.height; verticalAlignment: Text.AlignVCenter; visible: studioAdd.text.length === 0; text: "Add a task  ·  17:00 Title places it on the lane"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                                }
                            }
                        }
                        Item {
                            width: parent.width; height: 64
                            Rectangle {
                                x: 12; width: parent.width - 24; height: 56; radius: 10
                                color: Theme.panel
                                Rectangle { width: 5; height: parent.height; color: Theme.palette.accents.amber }
                                Text { x: 16; y: 8; text: today.nextUp ? "NEXT UP  ·  " + today.until(today.nextUp).toUpperCase() : "NEXT UP"; color: Theme.palette.accents.amber; font.family: today.mono; font.pixelSize: 10; font.letterSpacing: 0.6 }
                                Text { x: 16; y: 25; width: parent.width - 32; elide: Text.ElideRight; text: Tasks.error.length > 0 ? Tasks.error : today.nextUp ? today.nextUp.title : "Nothing else due today"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.bold: true }
                            }
                        }
                        Flow {
                            x: 12; width: parent.width - 24
                            spacing: 6
                            bottomPadding: 12
                            Repeater {
                                model: Theme.studio ? today.ordered.slice(0, 6) : []
                                delegate: Rectangle {
                                    id: chip
                                    required property var modelData
                                    width: 168; height: 30; radius: 8
                                    color: chipArea.containsMouse ? Theme.highlight : Theme.surface
                                    y: chipArea.containsMouse ? -2 : 0
                                    Rectangle { x: 10; anchors.verticalCenter: parent.verticalCenter; width: 10; height: 10; radius: 2; rotation: 45; color: chip.modelData.done ? "transparent" : Theme.palette.accents.amber; border.width: 2; border.color: Theme.palette.accents.amber }
                                    Text { x: 28; width: parent.width - 28 - 48; height: 30; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight; text: chip.modelData.title; color: chip.modelData.done ? Theme.muted : Theme.text; font.family: Theme.font; font.pixelSize: 11; font.strikeout: chip.modelData.done }
                                    Text { anchors { right: parent.right; rightMargin: 8 } height: 30; verticalAlignment: Text.AlignVCenter; text: today.dueText(chip.modelData); color: Theme.muted; font.family: today.mono; font.pixelSize: 10 }
                                    MouseArea { id: chipArea; anchors.fill: parent; hoverEnabled: true; onClicked: Tasks.setDone(chip.modelData.id, !chip.modelData.done) }
                                }
                            }
                        }
                    }
                    Rectangle { anchors.fill: parent; radius: parent.radius; color: "transparent"; border.color: Theme.border; border.width: 1 }
                }
            }
        }
    }
}
