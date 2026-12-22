"""Kiri Shell rendering, offline launcher and UWSM service lifetime in real UEFI."""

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


def ipc(method):
    return app("quickshell --config kirios ipc call launcher " + method)


def open_launcher(query=""):
    machine.send_key("meta_l-spc")
    machine.wait_until_succeeds(ipc("isOpen") + " | grep -qx true", timeout=30)
    if query:
        machine.send_chars(query)
    machine.sleep(1)


def wait_app(class_name):
    machine.wait_until_succeeds(app("hyprctl -j clients | jq -e 'any(.[]; (.class | ascii_downcase) == " + json.dumps(class_name) + ")'"), timeout=90)


def shell_pid():
    return int(machine.succeed(user("systemctl --user show kirios-shell.service -p MainPID --value")).strip())


def click(x, y):
    machine.succeed(app("hyprctl dispatch movecursor " + str(x) + " " + str(y)))
    machine.send_monitor_command("mouse_button 1")
    machine.send_monitor_command("mouse_button 0")


session_pid = login()
machine.succeed('nmcli networking off; test -z "$(ip -4 route show default)"')
shell_ready()
machine.succeed(user("! systemctl --user is-active quickshell.service"))
machine.succeed("test \"$(stat -c %U /proc/" + str(shell_pid()) + ")\" = kirios")
machine.sleep(2)
machine.screenshot("01-kiri-desktop")
old_pid = shell_pid()
machine.succeed(app("quickshell --config kirios --no-duplicate"))
assert shell_pid() == old_pid

open_launcher()
machine.screenshot("02-applications")
machine.send_key("esc")
machine.wait_until_succeeds(ipc("isOpen") + " | grep -qx false", timeout=30)

# Search input is literal data. Even a shell-like string must not execute.
open_launcher("; touch /tmp/kirios-launcher-injection")
machine.send_key("ret")
machine.sleep(1)
machine.succeed("test ! -e /tmp/kirios-launcher-injection")
machine.succeed(ipc("isOpen") + " | grep -qx true")
machine.screenshot("03-no-results")
machine.send_key("esc")

# Open with the actual panel button, then use keyboard selection/search.
click(150, 30)
machine.wait_until_succeeds(ipc("isOpen") + " | grep -qx true", timeout=30)
machine.send_chars("foot")
machine.send_key("down")
machine.send_key("up")
machine.send_key("ret")
wait_app("foot")
machine.send_chars("mkdir -p ~/Documents; printf shell-launch-ready > ~/Documents/shell-launch-ready\n")
machine.wait_for_file("/home/kirios/Documents/shell-launch-ready")

open_launcher("Thunar")
machine.send_key("ret")
wait_app("thunar")
machine.wait_until_succeeds(app("hyprctl -j clients | jq -e 'any(.[]; (.class | ascii_downcase) == \"thunar\" and (.title | test(\"[Bb]ulk [Rr]ename\") | not))'"), timeout=30)
open_launcher("Firefox")
machine.send_key("ret")
wait_app("firefox")
machine.send_key("ctrl-l")
machine.send_chars("file:///home/kirios/Documents/shell-launch-ready\n")
machine.sleep(3)
machine.screenshot("04-launched-apps")

# The panel requests the existing secure lock, which still requires PAM.
click(1230, 30)
machine.wait_until_succeeds(app("hyprctl -j locked | jq -e .locked"), timeout=30)
machine.sleep(1)
private_password()
machine.wait_until_fails("pgrep -u kirios -x hyprlock", timeout=30)

# App processes belong to UWSM app units, not the shell's control group.
clients = json.loads(machine.succeed(app("hyprctl -j clients")))
for client in clients:
    if client["class"].lower() in {"foot", "thunar", "firefox"}:
        group = machine.succeed("cat /proc/" + str(client["pid"]) + "/cgroup")
        assert "kirios-shell.service" not in group and "app-" in group, group

# Explicit stop stays stopped; the independent terminal binding remains usable.
old_pid = shell_pid()
machine.succeed(user("systemctl --user stop kirios-shell.service"))
machine.wait_until_fails("test -d /proc/" + str(old_pid), timeout=30)
machine.sleep(3)
machine.fail(user("systemctl --user is-active kirios-shell.service"))
machine.succeed(app("hyprctl -j clients | jq -e 'length >= 3'"))
machine.succeed(user("systemctl --user is-active graphical-session.target"))
machine.send_key("meta_l-ret")
machine.wait_until_succeeds(app("hyprctl -j clients | jq -e '[.[] | select(.class == \"foot\")] | length >= 2'"), timeout=30)
machine.screenshot("05-shell-stopped-recovery")
machine.succeed(user("systemctl --user start kirios-shell.service"))
shell_ready()
assert shell_pid() != old_pid

# A real shell crash restarts just the shell, preserving applications/session.
old_pid = shell_pid()
machine.succeed("kill -KILL " + str(old_pid))
machine.wait_until_succeeds(user("test \"$(systemctl --user show kirios-shell.service -p MainPID --value)\" != " + str(old_pid) + " && systemctl --user is-active kirios-shell.service"), timeout=30)
shell_ready()
machine.succeed("test -d /proc/" + str(session_pid))
machine.succeed(app("hyprctl -j clients | jq -e 'length >= 4'"))
machine.screenshot("06-shell-restarted")

# Session logout removes all surfaces and the service; no duplicate autostart.
# Hyprland's exec binding does not forward helper stderr to the journal. Use
# the manager's actual transaction/cancellation events as the native contract.
logout_cursor = machine.succeed(user("journalctl --user -b -n 1 --show-cursor --no-pager")).rsplit("-- cursor: ", 1)[1].strip()
machine.succeed(user("touch $XDG_RUNTIME_DIR/kirios-test-slow-portal"))
machine.succeed(user("systemctl --user restart --no-block xdg-desktop-portal.service"))
machine.wait_until_succeeds(user("test \"$(systemctl --user show xdg-desktop-portal.service -p ActiveState --value)\" = activating"), timeout=10)
machine.send_key("meta_l-shift-e")
greeter(session_pid)
machine.wait_until_succeeds(user("journalctl --user -b --after-cursor=" + shlex.quote(logout_cursor) + " --no-pager -o cat | grep -F 'Reached target Shutdown graphical session units.'"), timeout=30)
logout_records = machine.succeed(user("journalctl --user -b --after-cursor=" + shlex.quote(logout_cursor) + " --no-pager -o json"))
logout_messages = [json.loads(line)["MESSAGE"] for line in logout_records.splitlines()]
logout_evidence = {
    "conflictAttempts": sum("org.freedesktop.systemd1.TransactionIsDestructive" in message for message in logout_messages),
    "portalStartCancelled": any("xdg-desktop-portal.service: Control process exited, code=killed, status=15/TERM" in message for message in logout_messages),
    "shutdownTargetReached": any("Reached target Shutdown graphical session units." in message for message in logout_messages),
    "returnedToGreeter": True,
}
machine.succeed("rm -f /run/user/1000/kirios-test-slow-portal")
assert logout_evidence["conflictAttempts"] == 5, logout_evidence
assert logout_evidence["portalStartCancelled"] and logout_evidence["shutdownTargetReached"], logout_evidence
machine.wait_until_fails(user("systemctl --user is-active kirios-shell.service"), timeout=30)
machine.wait_until_fails("pgrep -u kirios -f '/bin/\\.quickshell'", timeout=30)
machine.sleep(3)
machine.fail(user("systemctl --user start kirios-shell.service"))
session_pid = login()
shell_ready()
machine.screenshot("07-second-login")
machine.succeed(user("grep -qx shell-launch-ready ~/Documents/shell-launch-ready"))

# Prove the same session boundary on actual compositor failure.
machine.succeed("kill -KILL " + str(session_pid))
greeter(session_pid)
machine.wait_until_fails(user("systemctl --user is-active kirios-shell.service"), timeout=30)
machine.sleep(3)
machine.fail(user("systemctl --user is-active graphical-session.target"))
session_pid = login()
shell_ready()
machine.send_key("meta_l-shift-e")
greeter(session_pid)

journal = machine.succeed(user("journalctl --user -b -u kirios-shell.service --no-pager -o cat"))
assert "Failed to load configuration" not in journal
assert "ReferenceError" not in journal and "TypeError" not in journal
machine.succeed(user("journalctl --user -b -u kirios-shell.service --no-pager -o cat > ~/shell-journal.txt"))
machine.copy_from_machine("/home/kirios/shell-journal.txt")
Path(machine.out_dir, "evidence.json").write_text(json.dumps({
    "schemaVersion": 1,
    "passed": True,
    "architecture": "x86_64-linux",
    "instrumentedTestVm": True,
    "freshIsoInstallationTested": False,
    "delayedPortalLogout": logout_evidence,
    "tests": [
        "password login automatically starts one unprivileged Kiri Shell service",
        "actual background and exclusive top panel render offline",
        "keyboard launcher opens, searches, accepts and dismisses; empty results stay safe",
        "panel mouse button opens launcher; selection keys and Enter launch Foot",
        "panel mouse lock uses Hyprlock and runtime-password PAM unlock",
        "shell-like query remains literal and does not execute",
        "launcher opens real Foot, Thunar and Firefox via UWSM app units",
        "explicit shell stop stays stopped; terminal fallback and existing apps work",
        "shell start and SIGKILL recovery preserve compositor and applications",
        "logout stops shell; inactive session refuses shell start; new login starts one panel",
        "product logout cancels a deliberately delayed portal startup through the fixed upstream UWSM shutdown target",
        "compositor SIGKILL returns to greeter and removes shell until password login",
        "no QML load, reference or type errors in shell journal",
    ],
    "limitations": [
        "native x86 virtio/llvmpipe test fixture only; ARM graphics unqualified",
        "fresh ISO desktop integration and Secure Boot remain pending",
        "mutable preferences, notifications and richer widgets are later work",
    ],
}, indent=2) + "\n")
password = ""
machine.shutdown()
