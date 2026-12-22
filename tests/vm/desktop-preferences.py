"""Mutable preferences: actual UI, atomic reload, activation and UEFI reboot."""

import json
import shlex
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
        machine.wait_until_succeeds(app("hyprctl -j layers | jq -e '[.[][][][]? | objects | select(.namespace? == \"kirios-panel\")] | length == 1'"), timeout=45)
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


def wait_preferences(expected):
    expression = ".preferences == " + json.dumps(expected, separators=(",", ":"))
    machine.wait_until_succeeds(app("quickshell --config kirios ipc call appearance state") + " | jq -e " + shlex.quote(expression), timeout=30)
    machine.sleep(1)


def saved_hash():
    return machine.succeed(user("sha256sum ~/.config/kirios/preferences.json")).split()[0]


session_pid = login()
shell_ready()
machine.succeed('nmcli networking off; test -z "$(ip -4 route show default)"')
machine.succeed(user("test -f ~/.config/kirios/preferences.json && test ! -L ~/.config/kirios/preferences.json && test \"$(stat -c '%a:%U' ~/.config/kirios/preferences.json)\" = 600:kirios"))
defaults = json.loads(machine.succeed("cat /etc/xdg/kirios/defaults.json"))
wait_preferences(defaults)
machine.screenshot("01-preferences-defaults")
initial_pid = shell_pid()

# Actual panel and appearance controls, no test-only mutation IPC.
click(1130, 30)
machine.wait_until_succeeds(app("quickshell --config kirios ipc call appearance state") + " | jq -e .open", timeout=30)
machine.sleep(1)
machine.screenshot("02-appearance-controls")
expected = dict(defaults)
# Each row names every choice in 96-unit buttons, right-aligned: the last is
# centred at x=858 and the one before it at x=754.
for x, y, field, value in [
    (754, 218, "accent", "teal"),
    (858, 266, "wallpaper", "plain"),
    (754, 314, "clockVisible", False),
    (858, 362, "clockPosition", "left"),
    (858, 410, "panelPosition", "bottom"),
    (754, 458, "desktopLabelVisible", False),
]:
    click(x, y)
    expected[field] = value
    wait_preferences(expected)
assert shell_pid() == initial_pid
assert state()["accent"] == "#94e2d5"
machine.screenshot("03-live-appearance")
machine.send_key("esc")
machine.wait_until_succeeds(app("quickshell --config kirios ipc call appearance state") + " | jq -e '(.open | not)'", timeout=30)
machine.wait_until_succeeds(app("hyprctl -j layers | jq -e '[.[][][][]? | objects | select(.namespace? == \"kirios-panel\" and .y >= 700)] | length == 1'"), timeout=30)
machine.screenshot("04-persistent-layout")

# CLI preview changes nothing; invalid input never becomes a command/path.
original_hash = saved_hash()
preview = json.loads(machine.succeed(user("kirictl preferences set accent amber --dry-run --json")))
assert preview["data"]["dryRun"] is True
assert preview["data"]["preferences"]["accent"] == "amber"
assert saved_hash() == original_hash
machine.fail(user("kirictl preferences set wallpaper '/tmp/; touch /tmp/kirios-pref-injection' --json"))
machine.succeed("test ! -e /tmp/kirios-pref-injection")
assert saved_hash() == original_hash

# External atomic CLI replacements are watched repeatedly, without restart.
for accent in ["amber", "blue", "teal"]:
    machine.succeed(user("kirictl preferences set accent " + accent + " --json"))
    expected["accent"] = accent
    wait_preferences(expected)
assert shell_pid() == initial_pid

# A valid manual atomic replacement uses the same strict reader contract.
# Then corrupt/future documents use defaults without silently overwriting them.
original_hash = saved_hash()
machine.succeed(user("cp ~/.config/kirios/preferences.json ~/.config/kirios/preserved.json"))
for contents in ["synthetic-secret-canary", '{"schemaVersion":999}', None]:
    if contents is None:
        # Large sparse fixture: Rust reads only 16 KiB + 1; the QML watcher
        # must not preload the untrusted document into the shell process.
        command = "truncate -s 268435456 ~/.config/kirios/replacement; chmod 600 ~/.config/kirios/replacement; mv ~/.config/kirios/replacement ~/.config/kirios/preferences.json"
    else:
        command = "printf %s " + shlex.quote(contents) + " > ~/.config/kirios/replacement; chmod 600 ~/.config/kirios/replacement; mv ~/.config/kirios/replacement ~/.config/kirios/preferences.json"
    machine.succeed(user(command))
    wait_preferences(defaults)
    assert shell_pid() == initial_pid
    assert state()["source"] == "defaults-invalid"
    invalid_hash = saved_hash()
    output = json.loads(machine.succeed(user("kirictl preferences get --json")))
    assert output["warnings"] and "synthetic-secret-canary" not in json.dumps(output)
    machine.fail(user("kirictl preferences set accent teal --json"))
    machine.succeed(user("kirictl preferences init --json"))
    assert saved_hash() == invalid_hash
machine.screenshot("05-corrupt-fallback")
machine.succeed(user("cp ~/.config/kirios/preserved.json ~/.config/kirios/replacement; mv ~/.config/kirios/replacement ~/.config/kirios/preferences.json"))
expected.update({"accent": "teal"})
wait_preferences(expected)
assert saved_hash() == original_hash

# Shell restart keeps the exact user document and restores its rendering.
machine.succeed(user("systemctl --user restart kirios-shell.service"))
shell_ready()
wait_preferences(expected)
assert saved_hash() == original_hash
assert shell_pid() != initial_pid

# Offline switch to a distinct prebuilt NixOS/Home Manager generation, using
# the normal integrated activation path. The VM never evaluates a fake writer.
machine.succeed("/run/current-system/specialisation/preferences-rebuild/bin/switch-to-configuration test", timeout=180)
machine.wait_for_unit("home-manager-kirios.service")
machine.succeed(user("grep -qx 'M2-04 alternate generation' ~/.local/share/kirios-activation-marker"))
assert saved_hash() == original_hash
shell_ready()
wait_preferences(expected)
machine.screenshot("06-after-activation")

# Actual disk-backed Limine/UEFI reboot and password login, not only restart.
# Return to the console first: the driver's Ctrl+Alt+Delete reboot gesture
# is intercepted while the compositor owns the seat.
old_boot = machine.succeed("cat /proc/sys/kernel/random/boot_id").strip()
machine.send_key("meta_l-shift-e")
greeter(session_pid)
machine.reboot()
machine.wait_for_unit("home-manager-kirios.service")
assert machine.succeed("cat /proc/sys/kernel/random/boot_id").strip() != old_boot
greeter()
session_pid = login()
shell_ready()
wait_preferences(expected)
assert saved_hash() == original_hash
machine.succeed(user("test ! -L ~/.config/kirios/preferences.json"))
machine.screenshot("07-after-reboot")

# Removal uses defaults live; init recreates only the absent file.
machine.succeed(user("mv ~/.config/kirios/preferences.json ~/.config/kirios/preferences.saved.json"))
wait_preferences(defaults)
assert state()["source"] == "defaults-missing"
machine.succeed(user("kirictl preferences init --json"))
wait_preferences(defaults)
assert state()["source"] == "user"
machine.succeed(user("mv ~/.config/kirios/preferences.saved.json ~/.config/kirios/preferences.json"))
wait_preferences(expected)

journal = machine.succeed(user("journalctl --user -b -u kirios-shell.service --no-pager -o cat"))
assert "Failed to load configuration" not in journal
assert "ReferenceError" not in journal and "TypeError" not in journal
machine.send_key("meta_l-shift-e")
greeter(session_pid)
Path(machine.out_dir, "evidence.json").write_text(json.dumps({
    "schemaVersion": 1,
    "passed": True,
    "architecture": "x86_64-linux",
    "instrumentedTestVm": True,
    "freshIsoInstallationTested": False,
    "preferencesSha256": original_hash,
    "persistedPreferences": expected,
    "tests": [
        "first-run user-owned regular file mode 0600, separate immutable defaults",
        "six real mouse controls change accent, wallpaper and widget visibility/positions live",
        "actual bottom panel geometry and unchanged shell PID after live changes",
        "CLI dry-run does not change bytes; unsafe values rejected without execution",
        "repeated external atomic replacements reload without restarting the shell",
        "corrupt, future and oversized JSON use safe defaults and preserve original bytes",
        "corrupt updates refuse and init never overwrites; manual repair reloads",
        "shell service restart preserves exact preference bytes and rendered choices",
        "distinct offline integrated NixOS/Home Manager activation preserves bytes",
        "actual Limine UEFI reboot and password login preserves bytes and choices",
        "deleted file falls back live; init creates only when absent",
        "product logout returns to greeter; no QML load/reference/type errors",
    ],
    "limitations": [
        "prebuilt test VM with shared store; fresh ISO desktop install is pending",
        "native x86 virtio/llvmpipe only; ARM graphics unqualified",
        "live theme applies to shell; other applications use declarative baseline tokens",
        "wallpapers are bundled geometry/plain only; arbitrary image import is future work",
    ],
}, indent=2) + "\n")
password = ""
machine.shutdown()
