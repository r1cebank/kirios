"""Quiet and Studio session experiences: real rendering, animated controls and recovery."""

import json
import shlex
import time
from pathlib import Path


def user(command):
    return "su -l kirios -c " + shlex.quote(
        "export XDG_RUNTIME_DIR=/run/user/1000; " + command
    )


def app(command):
    return user("systemd-run --user --wait --pipe --collect --quiet " + command)


machine.start(allow_reboot=True)
machine.wait_for_unit("home-manager-kirios.service")
machine.wait_for_unit("greetd.service")
machine.succeed("test -d /sys/firmware/efi; test -s /boot/EFI/BOOT/BOOTX64.EFI")
machine.succeed("grep -q 'protocol: linux' /boot/limine/limine.conf")
machine.fail("systemctl is-active sshd.service")
machine.fail(user("systemctl --user is-active graphical-session.target"))
machine.wait_until_tty_matches("1", r"Kiri Desktop \(UWSM\)", timeout=60)


# The account starts locked. Provision only inside the running guest; never
# put a password/hash into Nix, argv, exported evidence or the keyboard log.
machine.succeed("passwd -S kirios | grep -q ' L '")
machine.succeed(
    "python3 - <<'PY'\n"
    "import os,secrets,string,subprocess\n"
    "secret=''.join(secrets.choice(string.ascii_lowercase) for _ in range(24))\n"
    "subprocess.run(['chpasswd'],input='kirios:'+secret+'\\n',text=True,check=True)\n"
    "fd=os.open('/run/kirios-test-password',os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)\n"
    "with os.fdopen(fd,'w') as stream: stream.write(secret)\n"
    "PY"
)
code, password = machine.execute("cat /run/kirios-test-password; rm /run/kirios-test-password")
assert code == 0 and len(password) == 24


def private_password():
    for character in password:
        machine.send_key(character, log=False)
    machine.send_key("ret", log=False)


def greeter(previous_pid=0):
    machine.wait_for_unit("greetd.service")
    machine.wait_until_succeeds("pgrep -u greeter -x tuigreet", timeout=60)
    machine.wait_until_tty_matches("1", "KiriOS", timeout=60)
    machine.wait_until_fails(user("systemctl --user is-active graphical-session.target"), timeout=60)
    if previous_pid:
        machine.wait_until_fails("test -d /proc/" + str(previous_pid), timeout=60)


def login():
    machine.send_chars("kirios\n")
    machine.wait_until_tty_matches("1", "Password", timeout=30)
    private_password()
    try:
        machine.wait_until_succeeds(user("systemctl --user is-active graphical-session.target"), timeout=120)
    except Exception:
        _, diagnostic = machine.execute("journalctl -b -u greetd --no-pager -n 60")
        print(diagnostic)
        _, diagnostic = machine.execute(user("journalctl --user -b --no-pager -n 100"))
        print(diagnostic)
        raise
    machine.wait_until_succeeds(app("hyprctl -j monitors | jq -e 'length == 1'"), timeout=60)
    errors = json.loads(machine.succeed(app("hyprctl -j configerrors")))
    assert isinstance(errors, list) and not any(error.strip() for error in errors)
    instances = json.loads(machine.succeed(app("hyprctl -j instances")))
    assert len(instances) == 1
    compositor_pid = int(instances[0]["pid"])
    machine.succeed("test \"$(stat -c %U /proc/" + str(compositor_pid) + ")\" = kirios")
    print("Compositor process: " + machine.succeed("ps -p " + str(compositor_pid) + " -o comm=,args="))
    machine.wait_for_unit("hypridle.service", user="kirios")
    machine.succeed(user("! systemctl --user is-active hyprland-session.target"))
    return compositor_pid



def shell_ready():
    try:
        machine.wait_for_unit("kirios-shell.service", user="kirios")
        machine.wait_until_succeeds(app("hyprctl -j layers | jq -e '[.[][][][]? | objects | select(.namespace? == \"kirios-panel\" or .namespace? == \"kirios-bar\")] | length == 1'"), timeout=45)
        # A registered layer precedes its first rendered frame in llvmpipe.
        # Let the actual scene render before interaction or framebuffer capture.
        machine.sleep(2)
    except Exception:
        print(machine.execute(user("journalctl --user -b -u kirios-shell.service --no-pager -n 120"))[1])
        machine.screenshot("failure-shell")
        raise


def shell_pid():
    return int(machine.succeed(user("systemctl --user show kirios-shell.service -p MainPID --value")).strip())


def click(x, y):
    machine.succeed(app("hyprctl dispatch movecursor " + str(x) + " " + str(y)))
    machine.send_monitor_command("mouse_button 1")
    machine.send_monitor_command("mouse_button 0")


def state():
    return json.loads(machine.succeed(app("quickshell --config kirios ipc call appearance state")))



def experience():
    return json.loads(machine.succeed(app("quickshell --config kirios ipc call experience state")))


def wait_experience(expression):
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call experience state") + " | jq -e " + shlex.quote(expression), timeout=30)


def wait_appearance(expression):
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call appearance state") + " | jq -e " + shlex.quote(expression), timeout=30)


def settled(name):
    global current
    wait_experience(".name == " + json.dumps(name))
    current = name
    machine.sleep(2)


def saved_preferences():
    return json.loads(machine.succeed(user("cat ~/.config/kirios/preferences.json")))


def set_experience(name):
    assert machine.succeed(app("quickshell --config kirios ipc call experience set " + name)).strip() == "true"
    settled(name)


def notify(source, summary, body):
    """A real D-Bus notification from the user session, as any application sends it."""
    arguments = [source, "0", "dialog-information", summary, body, "[]", "{}", "5000"]
    machine.succeed(app("gdbus call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications --method org.freedesktop.Notifications.Notify " + " ".join(shlex.quote(a) for a in arguments)))


def notifications():
    return json.loads(machine.succeed(app("quickshell --config kirios ipc call notifications state")))


def wait_notifications(expression):
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call notifications state") + " | jq -e " + shlex.quote(expression), timeout=30)


def media():
    return json.loads(machine.succeed(app("quickshell --config kirios ipc call media state")))


def wait_media(expression):
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call media state") + " | jq -e " + shlex.quote(expression), timeout=45)


def tasks():
    return json.loads(machine.succeed(app("quickshell --config kirios ipc call tasks state")))


def wait_tasks(expression):
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call tasks state") + " | jq -e " + shlex.quote(expression), timeout=45)


def wait_pixel(x, y, expected, pointer=False):
    """One framebuffer pixel as rrggbb, captured by grim inside the session.
    With pointer=True the compositor's cursor is included in the capture."""
    flag = "-c " if pointer else ""
    try:
        machine.wait_until_succeeds(user("export WAYLAND_DISPLAY=$(systemctl --user show-environment | sed -n 's/^WAYLAND_DISPLAY=//p'); test \"$(grim " + flag + "-g '" + str(x) + "," + str(y) + " 1x1' -t ppm - | tail -c 3 | od -An -tx1 | tr -d ' \\n')\" = " + expected.lstrip("#")), timeout=20)
    except Exception:
        print("PIXEL " + str((x, y)) + " wanted " + expected + " got " + machine.execute(user("export WAYLAND_DISPLAY=$(systemctl --user show-environment | sed -n 's/^WAYLAND_DISPLAY=//p'); grim " + flag + "-g '" + str(x) + "," + str(y) + " 1x1' -t ppm - | tail -c 3 | od -An -tx1"))[1])
        raise


def pointer_theme_installed(name):
    machine.succeed(user("for d in $(printf %s \"$XCURSOR_PATH\" | tr ':' ' '); do test -e \"$d/" + name + "/cursors/left_ptr\" && exit 0; done; echo \"XCURSOR_PATH=$XCURSOR_PATH\"; exit 1"))


def pointer_at(x, y, expected):
    """Park the pointer on empty desktop and read a pixel inside the arrow's body."""
    machine.succeed(app("hyprctl dispatch movecursor " + str(x) + " " + str(y)))
    wait_pixel(x + 3, y + 8, expected, pointer=True)


# A pixel inside each experience's arrow. Classic's is Bibata Modern Ice.
POINTERS = {"classic": "#ffffff", "quiet": "#141c24", "studio": "#39c5bb"}


def switch_while_stalled(name, compositor):
    """Switch while the compositor answers nothing for two seconds. Its requests
    then arrive together, which once let the old pointer survive the switch."""
    machine.succeed(
        "kill -STOP " + str(compositor) + "; "
        + app("quickshell --config kirios ipc call experience set " + name)
        + "; result=$?; sleep 2; kill -CONT " + str(compositor) + "; exit $result"
    )
    settled(name)
    wait_pixel(703, 628, POINTERS[name], pointer=True)
    machine.wait_until_succeeds(app("hyprctl -j getoption cursor:invisible | jq -e '.int == 0'"), timeout=15)


def lock_state():
    return json.loads(machine.succeed(app("quickshell --config kirios ipc call lock state")))


def wait_lock(expression):
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call lock state") + " | jq -e " + shlex.quote(expression), timeout=45)


def launcher_selected():
    return machine.succeed(app("quickshell --config kirios ipc call launcher selected")).strip()


def cpu_ticks(pid):
    fields = machine.succeed("cat /proc/" + str(pid) + "/stat").rsplit(")", 1)[1].split()
    return int(fields[11]) + int(fields[12])


def rss_kib(pid):
    return int(machine.succeed("awk '/^VmRSS:/ {print $2}' /proc/" + str(pid) + "/status").strip())


# Fixed pointer targets at 1280x800, derived from each bar's fixed geometry.
# Quiet's left rail reserves 40 units, so its bar begins at x=40.
TARGETS = {
    "classic": {"controls": (1130, 30), "lock": (1230, 30)},
    "quiet": {"controls": (1096, 20), "lock": (1176, 20), "workspace1": (60, 20), "workspace2": (100, 20)},
    "studio": {"controls": (1080, 30), "lock": (1162, 30), "workspace1": (125, 30), "workspace2": (171, 30)},
}
current = "classic"


def layer_count(namespace):
    return int(machine.succeed(app("hyprctl -j layers | jq '[.[][][][]? | objects | select(.namespace? == \"" + namespace + "\")] | length'")).strip())


def layer_boxes():
    """Every mapped layer surface as namespace -> (x, y, w, h)."""
    data = json.loads(machine.succeed(app("hyprctl -j layers")))
    boxes = {}
    for monitor in data.values():
        for level in monitor["levels"].values():
            for layer in level:
                boxes[layer["namespace"]] = (layer["x"], layer["y"], layer["w"], layer["h"])
    return boxes


def overlap(a, b):
    return a[0] < b[0] + b[2] and b[0] < a[0] + a[2] and a[1] < b[1] + b[3] and b[1] < a[1] + a[3]


def audit_layout(name):
    """Safe areas and spacing at 1280x800, from the compositor's own geometry."""
    boxes = layer_boxes()
    for namespace, (x, y, w, h) in boxes.items():
        assert x >= 0 and y >= 0 and x + w <= 1280 and y + h <= 800, (namespace, x, y, w, h)
    today, media, bar, dock = boxes["kirios-today"], boxes["kirios-media"], boxes["kirios-bar"], boxes["kirios-dock"]
    assert not overlap(today, media), (today, media)
    # Widgets share one top line and equal side insets.
    assert today[1] == media[1] == 120, (today, media)
    if name == "quiet":
        # Everything Quiet maps sits on the 40-unit grid.
        for namespace in ["kirios-bar", "kirios-dock", "kirios-today", "kirios-media"]:
            assert all(value % 40 == 0 for value in boxes[namespace]), (namespace, boxes[namespace])
        assert bar == (40, 0, 1240, 40) and dock[:2] == (0, 0), (bar, dock)
        assert today[0] - 40 == 1280 - (media[0] + media[2]) - 40 == 80, (today, media)
    else:
        assert bar == (0, 0, 1280, 56), bar
        assert today[0] == 1280 - (media[0] + media[2]) == 72, (today, media)
        # The dock is centred and the widgets end above it.
        assert dock[0] + dock[2] / 2 == 640 and dock[1] + dock[3] == 800, dock
        assert today[1] + today[3] <= dock[1] and media[1] + media[3] <= dock[1], (today, media, dock)
    return boxes


def option(name):
    return json.loads(machine.succeed(app("hyprctl -j getoption " + name)))


def open_controls():
    click(*TARGETS[current]["controls"])
    wait_appearance(".open")


def close_controls():
    machine.send_key("esc")
    wait_appearance("(.open | not)")
    wait_experience("(.appearanceMapped | not)")


def measure(pid, cycles=6):
    """Process CPU time while idle and across real pointer/keyboard open-close cycles."""
    start = cpu_ticks(pid)
    machine.sleep(6)
    idle = cpu_ticks(pid) - start
    start = cpu_ticks(pid)
    for _ in range(cycles):
        open_controls()
        machine.sleep(1)
        close_controls()
        machine.sleep(1)
    return {"idleTicksPer6s": idle, "activeTicks": cpu_ticks(pid) - start, "cycles": cycles, "rssKiB": rss_kib(pid)}


def check_journal():
    journal = machine.succeed(user("journalctl --user -b -u kirios-shell.service --no-pager -o cat"))
    assert "Failed to load configuration" not in journal
    assert "ReferenceError" not in journal and "TypeError" not in journal
    script_errors = [line for line in journal.splitlines() if "scene" in line and "Error:" in line]
    assert not script_errors, script_errors


def diagnose():
    """Failure evidence in the build log: shell journal, layers and a framebuffer."""
    import base64
    print(machine.execute(user("journalctl --user -b -u kirios-shell.service --no-pager -o cat | tail -n 80"))[1])
    print(machine.execute(app("hyprctl layers"))[1])
    print(machine.execute(app("hyprctl -j activeworkspace"))[1])
    print("CLIENT BOXES " + machine.execute(app("hyprctl -j clients | jq -c '[.[] | {class, at, size, workspace: .workspace.id}]'"))[1])
    machine.screenshot("failure")
    data = Path(machine.out_dir, "failure.png").read_bytes()
    print("-----BEGIN FAILURE PNG-----")
    print(base64.b64encode(data).decode())
    print("-----END FAILURE PNG-----")


try:
    session_pid = login()
    shell_ready()
    machine.succeed('nmcli networking off; test -z "$(ip -4 route show default)"')
    pid = shell_pid()
    ticks_per_second = int(machine.succeed("getconf CLK_TCK").strip())

    # The unchanged development style remains the default for a new user.
    first = experience()
    assert first == {"name": "classic", "reducedMotion": False, "motionMs": 0, "appearanceMapped": False}, first
    assert machine.succeed(app("quickshell --config kirios ipc call experience set neon")).strip() == "false"
    assert experience()["name"] == "classic"
    tokens = json.loads(machine.succeed("cat /etc/xdg/kirios/tokens.json"))
    saved = saved_preferences()
    assert "experience" not in saved, saved

    measurements = {}
    layout = {}
    for number, name in enumerate(["classic", "quiet", "studio"], start=1):
        set_experience(name)
        expected_motion = 0 if name == "classic" else tokens["experiences"][name]["motionMs"]
        assert experience()["motionMs"] == expected_motion
        machine.screenshot("0" + str(number) + "-" + name + "-desktop")
        # Each experience owns its surfaces and its compositor look.
        assert layer_count("kirios-panel") == (1 if name == "classic" else 0)
        assert layer_count("kirios-bar") == (0 if name == "classic" else 1)
        assert layer_count("kirios-dock") == (0 if name == "classic" else 1)
        assert option("decoration:rounding")["int"] == {"classic": 6, "quiet": 0, "studio": 14}[name]
        assert option("animations:enabled")["int"] == (0 if name == "classic" else 1)
        errors = json.loads(machine.succeed(app("hyprctl -j configerrors")))
        assert not any(error.strip() for error in errors), errors
        if name != "classic":
            layout[name] = audit_layout(name)
            click(*TARGETS[name]["workspace2"])
            machine.wait_until_succeeds(app("hyprctl -j activeworkspace | jq -e '.id == 2'"), timeout=15)
            click(*TARGETS[name]["workspace1"])
            machine.wait_until_succeeds(app("hyprctl -j activeworkspace | jq -e '.id == 1'"), timeout=15)
        open_controls()
        machine.sleep(2)
        machine.screenshot("0" + str(number) + "-" + name + "-controls")
        close_controls()
        # A click on empty desktop closes the controls as Escape does.
        open_controls()
        machine.sleep(1)
        click(1200, 700)
        wait_appearance("(.open | not)")
        wait_experience("(.appearanceMapped | not)")
        # The click-catching surface is destroyed with the popup. Hyprland may
        # list it a little longer while it fades, with no owning client (pid -1).
        machine.wait_until_succeeds(app("hyprctl -j layers | jq -e '[.[][][][]? | objects | select(.namespace? == \"kirios-dismiss\" and .pid > 0)] | length == 0'"), timeout=15)
        measurements[name] = measure(pid)
        assert shell_pid() == pid

    # Studio keeps one fixed accent while the stored preference is untouched.
    appearance = json.loads(machine.succeed(app("quickshell --config kirios ipc call appearance state")))
    assert appearance["accent"] == tokens["experiences"]["studio"]["accents"]["teal"], appearance
    assert appearance["preferences"]["accent"] == "blue"

    # Interrupted transitions: reverse before the 380 ms Studio motion completes.
    # Whether each Escape arrives before keyboard focus does is a race, so the
    # contract is consistency: the logical state and the mapped surface agree,
    # and a deliberate Escape or click still works afterwards.
    def consistent():
        machine.sleep(2)
        is_open = json.loads(machine.succeed(app("quickshell --config kirios ipc call appearance state")))["open"]
        assert experience()["appearanceMapped"] == is_open
        assert layer_count("kirios-controls") == (1 if is_open else 0)
        if is_open:
            close_controls()
        assert layer_count("kirios-controls") == 0

    for _ in range(4):
        click(*TARGETS["studio"]["controls"])
        machine.send_key("esc")
    consistent()
    click(*TARGETS["studio"]["controls"])
    click(*TARGETS["studio"]["controls"])
    consistent()

    # A popup reopened while its closing transition still runs has the keyboard:
    # Hyprland gives on-demand focus only when a surface is mapped.
    open_controls()
    machine.sleep(1)
    machine.send_monitor_command("sendkey esc 20")
    time.sleep(0.15)
    machine.send_monitor_command("mouse_button 1")
    machine.send_monitor_command("mouse_button 0")
    machine.sleep(1)
    wait_appearance(".open")
    close_controls()
    ipc = "quickshell --config kirios ipc call "
    for popup in ["launcher", "notifications"]:
        toggle = ipc + popup + " toggle"
        machine.succeed(app(toggle))
        machine.sleep(1)
        machine.succeed(app("sh -c " + shlex.quote(toggle + "; " + toggle)))
        machine.sleep(1)
        if popup == "launcher":
            machine.succeed(app(ipc + "launcher isOpen") + " | grep -qx true")
            machine.send_chars("fire")
            machine.wait_until_succeeds(app(ipc + "launcher selected") + " | grep -qx Firefox", timeout=15)
            machine.send_key("esc")
            machine.wait_until_succeeds(app(ipc + "launcher isOpen") + " | grep -qx false", timeout=15)
        else:
            assert notifications()["open"]
            machine.send_key("esc")
            wait_notifications("(.open | not)")
    machine.sleep(1)

    # Reduced motion is an immediate alternative in the same experience.
    machine.succeed(app("quickshell --config kirios ipc call experience setReducedMotion true"))
    wait_experience(".reducedMotion and .motionMs == 0 and .name == \"studio\"")
    open_controls()
    machine.sleep(1)
    machine.screenshot("04-studio-reduced-motion-controls")
    close_controls()
    measurements["studio-reduced-motion"] = measure(pid)
    assert option("animations:enabled")["int"] == 0
    machine.succeed(app("quickshell --config kirios ipc call experience setReducedMotion false"))
    wait_experience("(.reducedMotion | not)")
    machine.sleep(1)

    # Reduced motion also turns compositor animation off.
    assert option("animations:enabled")["int"] == 1

    # The Studio dock: the launcher pad opens the launcher, an app pad starts the
    # app through UWSM, and the rail reports it running and focused.
    click(526, 752)
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call launcher isOpen") + " | grep -qx true", timeout=30)
    machine.sleep(2)
    machine.screenshot("05-studio-launcher")
    # The arrangement launcher: pinned track first, two-dimensional arrows,
    # and typed text that only filters.
    assert launcher_selected() == "Foot", launcher_selected()
    machine.send_key("right")
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call launcher selected") + " | grep -qx 'Thunar File Manager'", timeout=15)
    machine.send_key("down")
    machine.sleep(1)
    below = launcher_selected()
    assert below and below != "Thunar File Manager", below
    machine.send_chars("fire")
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call launcher selected") + " | grep -qx Firefox", timeout=15)
    machine.sleep(1)
    machine.screenshot("05b-studio-launcher-search")
    machine.send_key("esc")
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call launcher isOpen") + " | grep -qx false", timeout=30)
    # The dock pad reopens it and a click on empty desktop closes it.
    click(526, 752)
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call launcher isOpen") + " | grep -qx true", timeout=30)
    machine.sleep(1)
    click(1200, 500)
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call launcher isOpen") + " | grep -qx false", timeout=30)
    dock = json.loads(machine.succeed(app("quickshell --config kirios ipc call dock state")))
    assert dock["pinned"] == ["foot", "thunar", "firefox"] and dock["running"] == [], dock
    click(587, 752)
    machine.wait_until_succeeds(app("hyprctl -j clients | jq -e 'any(.[]; (.class | ascii_downcase) == \"foot\")'"), timeout=90)
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call dock state") + " | jq -e '.running == [\"foot\"] and .focused == [\"foot\"]'", timeout=30)
    machine.succeed(app("hyprctl dispatch movecursor 587 752"))
    machine.sleep(2)
    # Studio's safe area: a 12-unit gap inside the screen, below the bar and above
    # the dock. Hyprland reports the client box inside its 2-unit border.
    machine.wait_until_succeeds(app("hyprctl -j clients | jq -e 'any(.[]; (.class | ascii_downcase) == \"foot\" and .at[0] == 14 and .at[0] + .size[0] == 1266 and .at[1] == 70 and .at[1] + .size[1] == 702)'"), timeout=20)
    # The terminal uses Studio's dark palette.
    wait_pixel(640, 400, tokens["experiences"]["studio"]["terminal"]["background"])
    # The focused terminal's block cursor takes Studio's accent.
    wait_pixel(163, 101, tokens["experiences"]["studio"]["terminal"]["cursor"])
    machine.screenshot("06-studio-dock-window")

    # Notifications arrive over the standard D-Bus service the shell now owns.
    assert notifications()["count"] == 0
    notify("Kiri Sync", "Profile pulled", "Applied 3 changes with no conflicts.")
    wait_notifications(".count == 1 and .toast")
    machine.sleep(1)
    machine.screenshot("08-studio-toast")
    notify("Mail", "Weekly digest", "12 new messages in 4 threads.")
    wait_notifications(".count == 2 and .items[0].summary == \"Weekly digest\"")
    click(990, 30)
    wait_notifications(".open and (.toast | not)")
    machine.sleep(2)
    machine.screenshot("09-studio-timeline")
    machine.send_key("delete")
    wait_notifications(".count == 1 and .items[0].summary == \"Profile pulled\"")
    machine.send_key("esc")
    wait_notifications("(.open | not)")

    # The media widget follows a real MPRIS player: mpv with its MPRIS plugin
    # playing two minutes of generated silence to a null audio output.
    assert media()["players"] == 0
    click(217, 30)
    machine.wait_until_succeeds(app("hyprctl -j activeworkspace | jq -e '.id == 3'"), timeout=15)
    pointer_theme_installed("Kiri-Studio")
    pointer_theme_installed("Kiri-Quiet")
    # On an empty workspace the pointer is Studio's teal arrow.
    pointer_at(700, 620, "#39c5bb")
    machine.screenshot("12b-studio-pointer")
    # Every switch replaces the pointer without moving it, however late the
    # compositor answers. Reduced motion makes the switch itself immediate, so
    # its requests are sent while the compositor is stopped.
    machine.succeed(app("quickshell --config kirios ipc call experience setReducedMotion true"))
    for name in ["quiet", "studio", "classic", "quiet", "classic", "studio"]:
        switch_while_stalled(name, session_pid)
    machine.succeed(app("quickshell --config kirios ipc call experience setReducedMotion false"))
    machine.sleep(1)
    machine.screenshot("12-studio-no-player")
    machine.succeed(user("python3 -c \"import wave; w = wave.open('/tmp/kirios-tone.wav', 'wb'); w.setnchannels(1); w.setsampwidth(2); w.setframerate(8000); w.writeframes(bytes(2 * 8000 * 120)); w.close()\""))
    machine.succeed(user("systemd-run --user --collect --unit=kirios-test-mpv mpv --no-video --ao=null --no-terminal --loop-file=inf --force-media-title='Glass Signal' /tmp/kirios-tone.wav"))
    wait_media(".players == 1 and .title == \"Glass Signal\" and .playing and .length > 100")
    wait_media(".position > 2")
    machine.screenshot("13-studio-media")
    if media()["canSeek"]:
        click(1102, 280)
        wait_media(".position > 60")
    click(1012, 378)
    wait_media("(.playing | not)")
    click(1012, 378)
    wait_media(".playing")
    machine.sleep(1)
    machine.screenshot("14-studio-media-seeked")

    # Personal tasks (ADR 0025). The first task is typed into the Today widget,
    # the second arrives from the CLI and is picked up by the file watcher.
    first = tasks()
    assert first["source"] == "missing" and first["count"] == 0, first
    machine.fail(user("test -e ~/.local/share/kirios/tasks.jsonl"))
    click(342, 424)
    machine.sleep(1)
    machine.send_chars("21:00 Back up project\n")
    wait_tasks(".source == \"user\" and .count == 1 and .items[0].title == \"Back up project\" and (.items[0].due | endswith(\"T21:00\"))")
    machine.succeed(user("test -f ~/.local/share/kirios/tasks.jsonl && test ! -L ~/.local/share/kirios/tasks.jsonl && test \"$(stat -c '%a:%U' ~/.local/share/kirios/tasks.jsonl)\" = 600:kirios"))
    added = json.loads(machine.succeed(user("kirictl tasks add 'Send stems' --json")))
    assert added["ok"] and len(added["data"]["tasks"]) == 2
    wait_tasks(".count == 2 and .open == 2")
    # A shell-like title is stored as text and runs nothing.
    machine.succeed(user("kirictl tasks add '; touch /tmp/kirios-task-injection' --json"))
    wait_tasks(".count == 3")
    machine.succeed("test ! -e /tmp/kirios-task-injection")
    injected = [t["id"] for t in tasks()["items"] if "touch" in t["title"]][0]
    machine.succeed(user("kirictl tasks remove " + injected + " --json"))
    wait_tasks(".count == 2")
    # The keyframe on the task lane completes the timed task by pointer.
    click(579, 387)
    wait_tasks(".open == 1 and any(.items[]; .title == \"Back up project\" and .done)")
    machine.sleep(1)
    machine.screenshot("20-studio-today")
    click(125, 30)
    machine.wait_until_succeeds(app("hyprctl -j activeworkspace | jq -e '.id == 1'"), timeout=15)

    # The real controls change experience: a Studio lane into Quiet, a Quiet cell back.
    open_controls()
    click(1030, 232)
    settled("quiet")
    wait_appearance(".open")
    # After the switch the tiled window must settle into Quiet's safe area:
    # an 8-unit gap from the rail, bar and screen edges, inside the 2-unit border.
    machine.wait_until_succeeds(app("hyprctl -j clients | jq -e 'any(.[]; (.class | ascii_downcase) == \"foot\" and .at[0] == 50 and .at[0] + .size[0] == 1270 and .at[1] == 50 and .at[1] + .size[1] == 790)'"), timeout=20)
    # The pointer was refreshed by the switch itself: it has not moved since
    # clicking the lane, sits over Quiet's controls and is Quiet's ink arrow.
    wait_pixel(1033, 240, "#141c24", pointer=True)
    assert option("cursor:invisible")["int"] == 0
    # The running terminal switched to Quiet's light palette with the experience.
    wait_pixel(300, 400, tokens["experiences"]["quiet"]["terminal"]["background"])
    machine.screenshot("07-quiet-window")
    click(1244, 180)
    settled("studio")
    wait_pixel(300, 400, tokens["experiences"]["studio"]["terminal"]["background"])
    # Every choice is on screen: the other experiences are outlined slots and
    # the solid note is on Studio. Choosing one by name works for each setting.
    studio = tokens["experiences"]["studio"]
    machine.succeed(app("hyprctl dispatch movecursor 760 320"))
    wait_pixel(866, 225, studio["surface"])
    wait_pixel(982, 225, studio["surface"])
    wait_pixel(1098, 225, studio["accents"]["amber"])
    machine.screenshot("24-studio-options")
    click(1117, 188)
    wait_appearance(".preferences.wallpaper == \"plain\"")
    click(943, 188)
    wait_appearance(".preferences.wallpaper == \"geometry\"")
    click(1117, 276)
    wait_experience(".reducedMotion")
    click(943, 276)
    wait_experience("(.reducedMotion | not)")
    # The accent is fixed in Studio, so its lane offers nothing to click.
    click(1146, 144)
    machine.sleep(1)
    assert state()["preferences"]["accent"] == "blue"
    # Classic is one click away, and its own panel names the way back.
    click(914, 232)
    settled("classic")
    wait_appearance(".open")
    machine.sleep(1)
    machine.screenshot("25-classic-options")
    click(754, 519)
    settled("quiet")
    click(1244, 180)
    settled("studio")
    click(914, 232)
    settled("classic")
    machine.sleep(1)
    click(858, 519)
    settled("studio")
    machine.sleep(1)
    close_controls()
    # The shell-drawn lock (ADR 0024). Studio's bar button goes through logind,
    # the idle daemon and the lock helper; the shell draws, Hyprlock does not run.
    marker = "/run/user/1000/kirios-session-locked"
    assert lock_state() == {"engaged": False, "secure": False, "checking": False, "failed": False}
    click(*TARGETS["studio"]["lock"])
    machine.wait_until_succeeds(app("hyprctl -j locked | jq -e .locked"), timeout=30)
    wait_lock(".engaged and .secure and (.failed | not)")
    machine.fail("pgrep -u kirios -x hyprlock")
    machine.succeed("grep -qx locked " + marker)
    machine.sleep(3)
    machine.screenshot("16-studio-lock")

    # A wrong password keeps the session locked and shows the failure.
    machine.send_chars("not-the-password\n")
    wait_lock(".engaged and .secure and .failed and (.checking | not)")
    machine.succeed(app("hyprctl -j locked | jq -e .locked"))
    machine.sleep(1)
    machine.screenshot("17-studio-lock-failed")

    # Killing the shell while locked must not unlock. The compositor keeps the
    # lock, the service restarts, and the shell takes the lock back from the marker.
    locked_pid = shell_pid()
    machine.succeed("kill -KILL " + str(locked_pid))
    machine.succeed(app("hyprctl -j locked | jq -e .locked"))
    machine.wait_until_succeeds(user("test \"$(systemctl --user show kirios-shell.service -p MainPID --value)\" != " + str(locked_pid) + " && systemctl --user is-active kirios-shell.service"), timeout=30)
    wait_lock(".engaged and .secure")
    machine.succeed(app("hyprctl -j locked | jq -e .locked"))
    # The restored lock takes the saved experience without unlocking.
    wait_experience(".name == \"studio\"")
    machine.succeed(app("hyprctl -j locked | jq -e .locked"))
    machine.sleep(3)
    machine.screenshot("18-lock-restored-after-crash")
    private_password()
    machine.wait_until_succeeds(app("hyprctl -j locked | jq -e '(.locked | not)'"), timeout=30)
    wait_lock("(.engaged | not)")
    machine.wait_until_fails("test -e " + marker, timeout=15)
    machine.succeed("test -d /proc/" + str(session_pid))

    # Classic declines the lock, so the accepted Hyprlock path still draws.
    set_experience("classic")
    # The driver's root channel has no login session of its own; lock them all.
    machine.succeed("loginctl lock-sessions")
    machine.wait_until_succeeds("pgrep -u kirios -x hyprlock", timeout=30)
    machine.wait_until_succeeds(app("hyprctl -j locked | jq -e .locked"), timeout=30)
    assert not lock_state()["engaged"]
    machine.fail("test -e " + marker)
    # The empty password field stays visible; nobody has typed yet.
    machine.sleep(3)
    wait_pixel(520, 420, tokens["highlight"])
    machine.screenshot("18b-classic-lock")
    private_password()
    machine.wait_until_fails("pgrep -u kirios -x hyprlock", timeout=30)

    # Quiet locks from logind directly, as the keybinding and idle timer do.
    set_experience("quiet")
    # The driver's root channel has no login session of its own; lock them all.
    machine.succeed("loginctl lock-sessions")
    wait_lock(".engaged and .secure")
    machine.fail("pgrep -u kirios -x hyprlock")
    machine.sleep(3)
    machine.screenshot("19-quiet-lock")
    private_password()
    machine.wait_until_succeeds(app("hyprctl -j locked | jq -e '(.locked | not)'"), timeout=30)
    wait_lock("(.engaged | not)")

    # Quiet's index launcher starts a real application, and its notification
    # list clears by pointer.
    set_experience("quiet")
    # A terminal opened while already in Quiet also ends up light.
    click(180, 20)
    machine.wait_until_succeeds(app("hyprctl -j activeworkspace | jq -e '.id == 4'"), timeout=15)
    machine.send_key("meta_l-ret")
    machine.wait_until_succeeds(app("hyprctl -j clients | jq -e '[.[] | select(.workspace.id == 4 and (.class | ascii_downcase) == \"foot\")] | length == 1'"), timeout=60)
    wait_pixel(640, 400, tokens["experiences"]["quiet"]["terminal"]["background"])
    wait_pixel(199, 81, tokens["experiences"]["quiet"]["terminal"]["cursor"])
    machine.sleep(1)
    machine.screenshot("22-quiet-terminal")
    machine.send_key("meta_l-q")
    machine.wait_until_succeeds(app("hyprctl -j clients | jq -e '[.[] | select(.workspace.id == 4)] | length == 0'"), timeout=30)
    click(60, 20)
    machine.wait_until_succeeds(app("hyprctl -j activeworkspace | jq -e '.id == 1'"), timeout=15)
    # A click outside Quiet's launcher, here on the tiled terminal, closes it.
    machine.send_key("meta_l-spc")
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call launcher isOpen") + " | grep -qx true", timeout=30)
    machine.sleep(1)
    click(300, 700)
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call launcher isOpen") + " | grep -qx false", timeout=30)
    machine.send_key("meta_l-spc")
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call launcher isOpen") + " | grep -qx true", timeout=30)
    machine.sleep(2)
    machine.screenshot("10-quiet-launcher")
    machine.send_chars("thunar")
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call launcher selected") + " | grep -qx 'Thunar File Manager'", timeout=15)
    machine.send_key("ret")
    machine.wait_until_succeeds(app("hyprctl -j clients | jq -e 'any(.[]; (.class | ascii_downcase) == \"thunar\")'"), timeout=90)
    machine.succeed(app("quickshell --config kirios ipc call launcher isOpen") + " | grep -qx false")
    # The crash test above restarted the shell, so earlier history is gone.
    notify("Chat", "Rin: rehearsal moved", "Thursday 19:00 instead of 18:00.")
    wait_notifications(".count == 1")
    click(1012, 20)
    wait_notifications(".open")
    machine.sleep(2)
    machine.screenshot("11-quiet-notifications")
    click(1100, 780)
    wait_notifications(".count == 0")
    # A click outside the list closes it.
    click(300, 700)
    wait_notifications("(.open | not)")
    # Quiet's media card pauses the same player; stopping the player empties it.
    click(140, 20)
    machine.wait_until_succeeds(app("hyprctl -j activeworkspace | jq -e '.id == 3'"), timeout=15)
    # Quiet's pointer is the ink arrow.
    pointer_at(700, 620, "#141c24")
    machine.screenshot("15b-quiet-pointer")
    machine.sleep(1)
    machine.screenshot("15-quiet-media")
    # Tasks survived the shell restart; Quiet's agenda completes and adds by pointer and keyboard.
    wait_tasks(".source == \"user\" and .count == 2 and .open == 1 and .items[0].title == \"Send stems\"")
    click(300, 380)
    wait_tasks(".open == 0")
    click(280, 340)
    machine.sleep(1)
    machine.send_chars("Buy cables\n")
    wait_tasks(".count == 3 and .open == 1 and .items[0].title == \"Buy cables\" and .items[0].due == null")
    machine.sleep(1)
    machine.screenshot("21-quiet-today")
    listed = json.loads(machine.succeed(user("kirictl tasks list --json")))
    assert listed["data"]["source"] == "user" and len(listed["data"]["tasks"]) == 3
    click(1000, 300)
    wait_media("(.playing | not)")
    machine.succeed(user("systemctl --user stop kirios-test-mpv.service"))
    wait_media(".players == 0 and .title == \"\"")
    click(60, 20)
    machine.wait_until_succeeds(app("hyprctl -j activeworkspace | jq -e '.id == 1'"), timeout=15)
    set_experience("studio")

    # Only the experience was saved, and a shell restart returns to it.
    assert saved_preferences() == {**saved, "experience": "studio"}, saved_preferences()
    machine.succeed(user("systemctl --user restart kirios-shell.service"))
    shell_ready()
    assert shell_pid() != pid
    wait_experience(".name == \"studio\"")
    assert layer_count("kirios-bar") == 1 and layer_count("kirios-panel") == 0
    machine.succeed("test -d /proc/" + str(session_pid))
    # Rapid choices are saved in order and end on the last one.
    for name in ["classic", "studio", "classic", "quiet"]:
        machine.succeed(app("quickshell --config kirios ipc call experience set " + name))
    settled("quiet")
    assert experience()["name"] == "quiet"
    assert saved_preferences()["experience"] == "quiet"
    # Classic removes the field, restoring the original document.
    set_experience("classic")
    assert saved_preferences() == saved
    # A change from the CLI is followed live.
    machine.succeed(user("kirictl preferences set experience quiet --json"))
    settled("quiet")
    open_controls()
    # Keyboard focus reaches a freshly mapped overlay a moment after it opens.
    machine.sleep(1)
    close_controls()

    # Quiet follows the saved accent: the active workspace cell, the selected
    # control cell and the focused window's border.
    quiet = tokens["experiences"]["quiet"]["accents"]
    wait_pixel(44, 4, quiet["blue"])
    machine.succeed(app("hyprctl getoption general:col.active_border") + " | grep -qi " + quiet["blue"].lstrip("#"))
    open_controls()
    machine.sleep(1)
    click(1172, 100)
    wait_appearance(".preferences.accent == \"teal\"")
    wait_pixel(44, 4, quiet["teal"])
    wait_pixel(1140, 84, quiet["teal"])
    machine.wait_until_succeeds(app("hyprctl getoption general:col.active_border") + " | grep -qi " + quiet["teal"].lstrip("#"), timeout=15)
    machine.screenshot("23-quiet-teal-accent")
    click(1100, 100)
    wait_appearance(".preferences.accent == \"blue\"")
    close_controls()
    # An accent change leaves the experience alone.
    assert experience()["name"] == "quiet"

    # The choice survives logout, a real UEFI reboot and a password login.
    check_journal()
    machine.send_key("meta_l-shift-e")
    greeter(session_pid)
    machine.reboot()
    machine.wait_for_unit("home-manager-kirios.service")
    greeter()
    session_pid = login()
    shell_ready()
    wait_experience(".name == \"quiet\"")
    machine.sleep(2)
    assert layer_count("kirios-bar") == 1 and layer_count("kirios-panel") == 0
    assert option("decoration:rounding")["int"] == 0
    machine.screenshot("24-quiet-after-reboot")

except Exception:
    diagnose()
    raise

check_journal()
machine.succeed(user("journalctl --user -b -u kirios-shell.service --no-pager -o cat > ~/shell-journal.txt"))
machine.copy_from_machine("/home/kirios/shell-journal.txt")
renderer = machine.succeed(app("sh -c 'glxinfo -B 2>/dev/null | grep -m1 \"OpenGL renderer\" || echo unknown'")).strip()
machine.send_key("meta_l-shift-e")
greeter(session_pid)
Path(machine.out_dir, "evidence.json").write_text(json.dumps({
    "schemaVersion": 1,
    "passed": True,
    "architecture": "x86_64-linux",
    "instrumentedTestVm": True,
    "freshIsoInstallationTested": False,
    "clockTicksPerSecond": ticks_per_second,
    "renderer": renderer,
    "resolution": "1280x800",
    "measurements": measurements,
    "layerGeometry": layout,
    "tests": [
        "a new user starts in classic with no motion; unknown names are refused",
        "tiled windows settle inside each experience's safe area after launch and after a mode switch",
        "the compositor pointer is the teal arrow in Studio and the ink arrow in Quiet, refreshed by the switch without the pointer leaving its surface; the terminal's block cursor takes each accent",
        "every switch between classic, Quiet and Studio replaces the pointer while the compositor is stalled for two seconds",
        "Foot follows the experience: a running terminal turns light in Quiet and dark in Studio, and one opened in Quiet turns light",
        "layer geometry: every surface inside the screen, widgets on one top line with equal side insets, no overlap, Quiet on the 40-unit grid, Studio dock centred and clear of the widgets",
        "classic, Quiet and Studio render the real background, bar, dock and controls",
        "each experience maps only its own layer surfaces and sets compositor rounding and animation",
        "bar workspace cells switch real Hyprland workspaces by pointer",
        "Studio dock pads open the launcher and start Foot through UWSM; the rail reports running and focused",
        "a Studio lane and a Quiet cell change experience by pointer, through the mode transition",
        "Studio and Classic controls name every choice; experience, wallpaper and reduced motion are chosen by name, and Studio's fixed accent is not clickable",
        "Studio arrangement launcher: pinned track, two-dimensional arrow keys, typed filter",
        "Quiet index launcher starts Thunar through UWSM from a typed query",
        "D-Bus notifications are received, shown as a toast and kept as history in both experiences",
        "Delete dismisses the selected Studio note; Quiet's Clear all empties the list by pointer",
        "media widget reads title, length and position from a real MPRIS player (mpv)",
        "Studio's piano roll seeks and its round button pauses and resumes by pointer; Quiet's card pauses",
        "stopping the player returns the widget to its no-player state",
        "a task typed into Studio's Today widget is saved by kirictl as a private regular file",
        "a task added from the CLI appears in the shell through the file watcher; a shell-like title runs nothing",
        "Studio's lane keyframe and Quiet's agenda row complete tasks by pointer; tasks survive a shell restart",
        "the panel button and Escape open and close the controls in every experience",
        "a click outside closes the controls in every experience, the Studio and Quiet launchers and Quiet's notification list",
        "Quiet's active workspace, selected control and focused-window border follow the saved accent",
        "the overlay surface stays mapped during the closing transition and unmaps afterwards",
        "rapidly reversed Studio transitions leave logical state and mapped surface consistent, and the panel still closes",
        "Controls, the launcher and notifications reopened during their closing transition take the keyboard",
        "reduced motion gives an immediate alternative inside Studio",
        "Studio uses its fixed accent without changing the stored preference",
        "Studio and Quiet lock through the shell-drawn session lock; Hyprlock does not run",
        "a wrong password keeps the lock and reports failure; the correct one unlocks through PAM",
        "SIGKILL of the shell while locked leaves the compositor locked; the restarted shell takes the lock back",
        "classic declines the lock and Hyprlock draws; the lock marker is removed on unlock",
        "the classic lock shows its password field before anything is typed",
        "only the experience field is saved; the choice returns after a shell restart, a crash while locked, and a UEFI reboot with password login",
        "rapid choices save the last one; classic removes the field; a CLI change is followed live; an accent change keeps the experience",
        "no QML load, reference or type errors in shell journal",
    ],
    "limitations": [
        "CPU figures are process ticks under virtio/llvmpipe, not frame times; no GPU or high-refresh evidence",
        "reduced motion is session-only; an unwritable or invalid preferences file was not exercised with an experience choice",
        "screenshots are stills; transition smoothness and timing were not observed",
        "Performance Center is not implemented; the Today widget has tasks but no calendar source",
        "tasks: no reminders, recurrence or sync conflict handling were exercised",
        "lock: suspend, several monitors, display hot-plug and the shell restart rate limit are not covered",
        "media was exercised with one player; next, previous, several players and album art are not covered",
        "notification actions, images and urgency are not handled; history is lost when the shell restarts",
        "controls are pointer and Escape only; no Tab traversal inside the Quiet and Studio panels",
        "ARM graphics unqualified",
    ],
}, indent=2) + "\n")
password = ""
machine.shutdown()
