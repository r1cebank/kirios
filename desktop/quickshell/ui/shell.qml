import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Hyprland

ShellRoot {
    id: root
    property bool launcherOpen: false
    property bool appearanceOpen: false
    property bool notificationsOpen: false
    readonly property int notificationCount: notifications.count
    // The overlay stays mapped while its closing transition runs; "revealed"
    // drives the transition one event-loop turn after the surface is shown.
    // Reopening during that transition maps the surface afresh: Hyprland gives
    // on-demand keyboard focus only on map, so a kept surface would ignore Escape.
    property bool appearanceShown: false
    property bool appearanceRevealed: false
    onAppearanceOpenChanged: {
        if (appearanceOpen) {
            appearanceHide.stop();
            appearanceShown = false;
            appearanceShown = true;
            Qt.callLater(() => { root.appearanceRevealed = root.appearanceOpen; });
        } else {
            appearanceRevealed = false;
            if (Theme.motionMs > 0)
                appearanceHide.restart();
            else
                appearanceShown = false;
        }
    }
    Timer {
        id: appearanceHide
        interval: Theme.motionMs + 40
        onTriggered: root.appearanceShown = root.appearanceOpen
    }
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

    function toggleNotifications() {
        welcome.opened = false;
        launcherOpen = false;
        appearanceOpen = false;
        notificationsOpen = !notificationsOpen;
    }
    function toggleAppearance() {
        welcome.opened = false;
        launcherOpen = false;
        notificationsOpen = false;
        appearanceOpen = !appearanceOpen;
    }

    // The user's choice: show it now and save it. If saving fails the choice
    // still holds for this session and the controls show the error.
    function switchExperience(name) {
        if (Experience.names.indexOf(name) < 0)
            return false;
        showExperience(name, true);
        Preferences.set("experience", name);
        return true;
    }
    // Changing experience plays the target's transition unless motion is
    // reduced or the target is the unanimated classic style.
    function showExperience(name, animated) {
        if (name === (wipe.running ? wipe.target : Experience.name))
            return;
        wipe.cancel();
        if (!animated || name === "classic" || Experience.reducedMotion)
            Experience.set(name);
        else
            wipe.play(name);
    }
    // The saved choice is followed only when it changes, so an unrelated
    // preference change cannot undo a session choice that failed to save.
    // The first read, at login or after a shell restart, applies at once.
    property string savedExperience: ""
    Connections {
        target: Preferences
        function onSettled() {
            const saved = Preferences.value.experience || "classic";
            if (saved === root.savedExperience)
                return;
            const first = root.savedExperience === "";
            root.savedExperience = saved;
            root.showExperience(saved, !first);
        }
    }
    // If the first read never finishes, classic still appears.
    Timer {
        interval: 2000
        running: root.savedExperience === ""
        onTriggered: root.savedExperience = "classic"
    }

    // Window gaps, borders, rounding and animation follow the experience.
    // The argument vector is fixed text built here, never user input.
    // Classic reloads the declarative configuration unchanged.
    function compositorBatch() {
        // Read the session state directly: dependent Theme bindings may not
        // have been re-evaluated yet when a change handler runs.
        const motion = !Experience.reducedMotion;
        if (Experience.name === "quiet")
            return ["keyword general:gaps_in 4", "keyword general:gaps_out 8", "keyword general:border_size 2",
                quietBorder(), "keyword general:col.inactive_border rgba(141c2433)",
                "keyword decoration:rounding 0", "keyword bezier kiriquiet,0.2,0,0,1",
                "keyword animation windows,1,1.4,kiriquiet,slide", "keyword animation workspaces,1,1.6,kiriquiet,slide",
                "keyword animation fade,1,1.4,kiriquiet", "keyword animations:enabled " + (motion ? "true" : "false")].join(" ; ");
        return ["keyword general:gaps_in 6", "keyword general:gaps_out 12", "keyword general:border_size 2",
            "keyword general:col.active_border rgba(39c5bbff) rgba(ee4f8bff) 45deg", "keyword general:col.inactive_border rgba(2b4047ff)",
            "keyword decoration:rounding 14", "keyword bezier kiristudio,0.2,0.9,0.25,1.12",
            "keyword animation windows,1,3.8,kiristudio,popin 82%", "keyword animation workspaces,1,3.8,kiristudio,slide",
            "keyword animation fade,1,3,kiristudio", "keyword animation border,1,3,kiristudio",
            "keyword animations:enabled " + (motion ? "true" : "false")].join(" ; ");
    }
    // Built from the token file and the saved preference, not from Theme's
    // dependent bindings, for the same reason as above. Hex digits only.
    function quietBorder() {
        const hex = String(Theme.tokens.experiences.quiet.accents[Preferences.value.accent] || Theme.tokens.experiences.quiet.text);
        return "keyword general:col.active_border rgba(" + hex.replace(/[^0-9a-fA-F]/g, "").slice(0, 6) + "ff)";
    }
    function applyCompositor() {
        compositorDue = true;
        nextRequest();
    }
    // Foot switches between its two packaged palettes on a signal: light for
    // Quiet, dark for Studio and classic. A terminal opened later starts dark,
    // so it is signalled when its window appears. Fixed argument vector.
    readonly property int terminalCount: ToplevelManager.toplevels.values.filter(t => (t.appId || "").toLowerCase() === "foot").length
    function applyTerminal() {
        Quickshell.execDetached(["pkill", Experience.name === "quiet" ? "-USR2" : "-USR1", "-x", "foot"]);
    }
    // The compositor's pointer theme follows the experience. Theme names come
    // from the packaged tokens. The pinned Hyprland keeps the old theme's image
    // for a repeated cursor name; only showing a hidden cursor again reads the
    // new theme, and it notices cursor:invisible on a 500 ms tick.
    function pointerBatch() {
        const name = Experience.name === "classic" ? Theme.tokens.pointer : Theme.tokens.experiences[Experience.name].pointer;
        return "setcursor " + name + " " + Theme.tokens.pointerSize + " ; keyword cursor:invisible true";
    }
    function applyPointer() {
        pointerDue = true;
        nextRequest();
    }
    // Compositor requests run one at a time, each after Hyprland answered the
    // one before: classic's reload clears cursor:invisible, so it must come
    // before the hide, and the hold must start when the hide took effect, not
    // when hyprctl was started. A slow machine can then only lengthen the hide.
    property bool compositorDue: false
    property bool pointerDue: false
    property bool revealDue: false
    property string request: ""
    function nextRequest() {
        if (request !== "" || requestRetry.running)
            return;
        if (compositorDue) {
            compositorDue = false;
            send("compositor", Experience.name === "classic" ? ["reload"] : ["--batch", compositorBatch()]);
        } else if (pointerDue) {
            pointerDue = false;
            revealDue = false;
            pointerHold.stop();
            send("hide", ["--batch", pointerBatch()]);
        } else if (revealDue) {
            revealDue = false;
            send("reveal", ["keyword", "cursor:invisible", "false"]);
        }
    }
    function send(kind, args) {
        request = kind;
        hyprctl.command = ["hyprctl"].concat(args);
        hyprctl.running = true;
    }
    function requestDone(exitCode) {
        const kind = request;
        request = "";
        if (exitCode !== 0) {
            // hyprctl gives up after five seconds without an answer. Ask again:
            // every request may be repeated, and a hide without its reveal
            // would leave no pointer.
            if (kind === "compositor") compositorDue = true;
            else if (kind === "hide") pointerDue = true;
            else revealDue = true;
            requestRetry.restart();
            return;
        }
        if (kind === "hide")
            pointerHold.restart();
        nextRequest();
    }
    Process {
        id: hyprctl
        onExited: (exitCode, exitStatus) => Qt.callLater(root.requestDone, exitStatus === 0 ? exitCode : 1)
    }
    Timer { id: requestRetry; interval: 1000; onTriggered: root.nextRequest() }
    // Longer than one tick. The tick is due within 500 ms of the answered hide,
    // and Hyprland's event loop runs due timers before it reads a new request,
    // so the reveal is always handled after a tick saw the pointer hidden.
    Timer {
        id: pointerHold
        interval: 600
        onTriggered: { root.revealDue = true; root.nextRequest(); }
    }
    onTerminalCountChanged: if (Experience.name === "quiet" && terminalCount > 0) applyTerminal()
    Component.onCompleted: { applyTerminal(); applyPointer(); }
    Connections {
        target: Experience
        function onNameChanged() { root.applyCompositor(); root.applyTerminal(); root.applyPointer(); }
        function onReducedMotionChanged() { if (Experience.name !== "classic") root.applyCompositor(); }
    }
    Connections {
        target: Preferences
        function onValueChanged() { if (Experience.name === "quiet") root.applyCompositor(); }
    }

    ExperienceBar { shell: root }
    ExperienceDock { id: experienceDock; shell: root }
    ControlsPanel { shell: root }
    ThemedLauncher { id: themedLauncher; shell: root }
    Notifications { id: notifications; shell: root }
    MediaWidget { id: mediaWidget; shell: root }
    TodayWidget { id: todayWidget; shell: root }
    SessionLock { id: sessionLock; shell: root }
    readonly property string mediaTitle: mediaWidget.title
    ModeWipe { id: wipe }

    function toggleLauncher() {
        welcome.opened = false;
        query = "";
        appearanceOpen = false;
        notificationsOpen = false;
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
        function selected(): string { return Theme.classic ? "" : themedLauncher.selectedName; }
    }

    IpcHandler {
        target: "appearance"
        function state(): string { return JSON.stringify({ preferences: Preferences.value, source: Preferences.source, accent: String(Theme.accent), open: root.appearanceOpen }); }
    }
    IpcHandler {
        target: "experience"
        function set(name: string): bool { return root.switchExperience(name); }
        function setReducedMotion(value: bool): void { Experience.reducedMotion = value; }
        function state(): string { return JSON.stringify({ name: Experience.name, reducedMotion: Experience.reducedMotion, motionMs: Theme.motionMs, appearanceMapped: root.appearanceShown }); }
    }
    IpcHandler {
        target: "notifications"
        function toggle(): void { root.toggleNotifications(); }
        function state(): string { return JSON.stringify(notifications.state()); }
    }
    IpcHandler {
        target: "tasks"
        function state(): string { return JSON.stringify(todayWidget.state()); }
    }
    IpcHandler {
        target: "lock"
        function engage(): bool { return sessionLock.engage(); }
        function state(): string { return JSON.stringify(sessionLock.state()); }
    }
    IpcHandler {
        target: "media"
        function state(): string { return JSON.stringify(mediaWidget.state()); }
    }
    IpcHandler {
        target: "dock"
        function state(): string { return JSON.stringify(experienceDock.state()); }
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
                visible: Theme.classic && Preferences.value.wallpaper === "geometry"
                fillMode: Image.PreserveAspectCrop
            }
            Image {
                anchors.fill: parent
                source: "assets/studio.svg"
                visible: Theme.studio && Preferences.value.wallpaper === "geometry"
                fillMode: Image.PreserveAspectCrop
            }
            // Quiet draws its 40-unit grid once per size change; nothing animates.
            Canvas {
                anchors.fill: parent
                visible: Theme.quiet && Preferences.value.wallpaper === "geometry"
                onVisibleChanged: requestPaint()
                onPaint: {
                    const ctx = getContext("2d");
                    ctx.reset();
                    ctx.strokeStyle = Qt.rgba(0.08, 0.11, 0.14, 0.12);
                    ctx.lineWidth = 1;
                    ctx.beginPath();
                    for (let x = 0.5; x < width; x += 40) { ctx.moveTo(x, 0); ctx.lineTo(x, height); }
                    for (let y = 0.5; y < height; y += 40) { ctx.moveTo(0, y); ctx.lineTo(width, y); }
                    ctx.stroke();
                }
            }
            Column {
                // Quiet and Studio have their own desktop widgets and launcher pad.
                visible: Theme.classic && Preferences.value.desktopLabelVisible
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
            // Not before the saved experience is known, or it would flash at login.
            visible: Theme.classic && root.savedExperience !== ""
            implicitHeight: 60
            exclusiveZone: 60
            WlrLayershell.namespace: "kirios-panel"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            color: "transparent"
            Rectangle {
                anchors { fill: parent; margins: Theme.quiet ? 0 : 8 }
                radius: Theme.studio ? 22 : Theme.radius
                color: Theme.panel
                border.color: Theme.border
                border.width: Theme.quiet ? 0 : 1
                Rectangle {
                    visible: Theme.quiet
                    height: 1
                    color: Theme.border
                    anchors { left: parent.left; right: parent.right; bottom: Preferences.value.panelPosition === "top" ? parent.bottom : undefined; top: Preferences.value.panelPosition === "top" ? undefined : parent.top }
                }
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

    OutsideClose {
        open: root.appearanceOpen && Theme.classic
        onDismissed: root.appearanceOpen = false
    }
    PanelWindow {
        visible: root.appearanceShown && Theme.classic
        anchors.top: true
        margins.top: 100
        implicitWidth: Math.min(580, screen.width - 32)
        implicitHeight: 640
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "kirios-appearance"
        WlrLayershell.keyboardFocus: root.appearanceOpen && Theme.classic ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None
        color: "transparent"
        Rectangle {
            anchors.fill: parent
            color: Theme.panel; radius: Theme.radius
            border.color: Theme.accent; border.width: 2
            // Quiet: a short fade and 8-unit drop. Studio: a longer drop with
            // overshoot and rows that arrive in sequence. Classic: immediate.
            opacity: root.appearanceRevealed ? 1 : 0
            scale: root.appearanceRevealed || !Theme.studio ? 1 : 0.94
            transformOrigin: Item.Top
            transform: Translate {
                y: root.appearanceRevealed ? 0 : (Theme.studio ? -28 : -8)
                Behavior on y { NumberAnimation { duration: Theme.motionMs; easing.type: Theme.studio ? Easing.OutBack : Easing.OutCubic } }
            }
            Behavior on opacity { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutCubic } }
            Behavior on scale { NumberAnimation { duration: Theme.motionMs; easing.type: Easing.OutBack } }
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
                        { label: "Clock visible", field: "clockVisible", values: [false, true] },
                        { label: "Clock position", field: "clockPosition", values: ["right", "left"] },
                        { label: "Panel position", field: "panelPosition", values: ["top", "bottom"] },
                        { label: "Desktop label", field: "desktopLabelVisible", values: [false, true] }
                    ]
                    delegate: OptionRow {
                        required property var modelData
                        label: modelData.label
                        values: modelData.values
                        current: Preferences.value[modelData.field]
                        locked: Preferences.busy
                        onChosen: value => Preferences.set(modelData.field, value)
                    }
                }
                Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.border }
                OptionRow {
                    label: "Experience"
                    values: Experience.names
                    current: Experience.name
                    onChosen: value => root.switchExperience(value)
                }
                OptionRow {
                    label: "Reduced motion"
                    values: [false, true]
                    current: Experience.reducedMotion
                    onChosen: value => Experience.reducedMotion = value
                }
                Text {
                    Layout.fillWidth: true
                    text: "Reduced motion applies to this session only." + (Theme.accentFixed ? " Studio uses one fixed accent." : "")
                    wrapMode: Text.WordWrap
                    color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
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

    OutsideClose {
        open: root.launcherOpen && Theme.classic
        onDismissed: root.launcherOpen = false
    }
    PanelWindow {
        id: launcher
        visible: root.launcherOpen && Theme.classic
        anchors.top: true
        margins.top: 100
        implicitWidth: Math.min(580, screen.width - 32)
        implicitHeight: Math.min(540, screen.height - 130)
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "kirios-launcher"
        WlrLayershell.keyboardFocus: root.launcherOpen && Theme.classic ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None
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
            radius: Theme.classic ? 16 : Theme.radius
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
                    background: Rectangle { color: Theme.surface; radius: Theme.controlRadius; border.color: search.activeFocus ? Theme.accent : Theme.border }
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
                        background: Rectangle { radius: Theme.controlRadius; color: entryDelegate.highlighted || entryDelegate.hovered ? Theme.highlight : "transparent" }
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
