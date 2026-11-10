"""Password greeter, offline applications and session recovery in real UEFI."""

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
machine.screenshot("01-greeter")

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


# PAM must reject a wrong password without starting any compositor.
machine.send_chars("kirios\n")
machine.wait_until_tty_matches("1", "Password", timeout=30)
machine.send_chars("incorrect-password\n")
machine.wait_until_tty_matches("1", "[Ff]ail|[Ii]ncorrect|[Aa]uthentication", timeout=30)
machine.fail(user("systemctl --user is-active graphical-session.target"))
# Reset just the unprivileged greeter after the negative authentication case,
# avoiding assumptions about its error-dismissal key or form focus.
machine.succeed("pkill -u greeter -x tuigreet")
greeter()
session_pid = login()

# Keep the test offline independently of the host/Nix binary cache. Use only
# user-owned local files; there is no Git login or remote page prerequisite.
machine.succeed('nmcli networking off; test -z "$(ip -4 route show default)"')
machine.succeed(user("mkdir -p ~/Documents; printf '<!doctype html><title>KiriOS offline browser check</title><h1>KiriOS</h1><p>Firefox is rendering this local page without a network connection.</p>' > ~/Documents/kirios-offline.html"))

machine.send_key("meta_l-ret")
machine.wait_until_succeeds(app("hyprctl -j clients | jq -e 'any(.[]; .class == \"foot\")'"), timeout=60)
machine.send_chars("printf terminal-ready > ~/Documents/terminal-ready\n")
machine.wait_for_file("/home/kirios/Documents/terminal-ready", timeout=60)
machine.succeed("test \"$(stat -c %U /home/kirios/Documents/terminal-ready)\" = kirios")

machine.send_key("meta_l-e")
machine.wait_until_succeeds(app("hyprctl -j clients | jq -e 'any(.[]; (.class | ascii_downcase) == \"thunar\")'"), timeout=60)
machine.send_key("ctrl-l")
machine.send_chars("/home/kirios/Documents\n")
machine.sleep(1)
machine.send_key("ctrl-shift-n")
machine.send_chars("created-in-thunar\n")
machine.wait_for_file("/home/kirios/Documents/created-in-thunar", timeout=60)
machine.succeed("test -d /home/kirios/Documents/created-in-thunar; test \"$(stat -c %U /home/kirios/Documents/created-in-thunar)\" = kirios")

machine.send_key("meta_l-b")
machine.wait_until_succeeds(app("hyprctl -j clients | jq -e 'any(.[]; (.class | ascii_downcase) == \"firefox\")'"), timeout=120)
machine.send_key("ctrl-l")
machine.send_chars("file:///home/kirios/Documents/kirios-offline.html\n")
try:
    machine.wait_until_succeeds(app("hyprctl -j clients | jq -e 'any(.[]; .title | contains(\"KiriOS offline browser check\"))'"), timeout=60)
except Exception:
    machine.screenshot("failure-browser")
    print("Browser failure clients: " + machine.succeed(app("hyprctl -j clients")))
    _, diagnostic = machine.execute(user("journalctl --user -b --no-pager -n 100"))
    print(diagnostic)
    raise
machine.sleep(2)
machine.screenshot("02-offline-apps")
machine.succeed(app("hyprctl systeminfo > /home/kirios/systeminfo.txt"))
machine.succeed(app("eglinfo -B -p wayland > /home/kirios/eglinfo.txt"))
machine.succeed(app("hyprctl -j clients > /home/kirios/clients.json"))

# Product logout must end the entire UWSM session and return to authentication.
machine.send_key("meta_l-shift-e")
greeter(session_pid)
machine.wait_until_fails("pgrep -u kirios -x hypridle", timeout=60)
machine.sleep(3)
machine.fail(user("systemctl --user is-active graphical-session.target"))
session_pid = login()

# A real compositor crash must return to the greeter, without autologin or an
# infinite relaunch. A later explicit password login must still work.
machine.succeed("kill -KILL " + str(session_pid))
greeter(session_pid)
machine.sleep(5)
machine.fail(user("systemctl --user is-active graphical-session.target"))
machine.screenshot("03-crash-recovery")
session_pid = login()
machine.send_key("meta_l-shift-e")
greeter(session_pid)

# Even complete greeter failure leaves an independently authenticated TTY2.
machine.succeed("systemctl stop greetd.service")
machine.send_key("ctrl-alt-f2")
machine.wait_until_tty_matches("2", "login:", timeout=60)
machine.send_chars("kirios\n")
machine.wait_until_tty_matches("2", "Password:", timeout=30)
private_password()
machine.wait_until_tty_matches("2", "kirios@", timeout=60)
machine.send_chars("printf tty-recovery > ~/Documents/tty-recovery\n")
machine.wait_for_file("/home/kirios/Documents/tty-recovery", timeout=60)
machine.screenshot("04-tty-recovery")
machine.send_chars("sudo -k; sudo systemctl start greetd.service && printf sudo-recovered > ~/Documents/sudo-recovered\n")
machine.wait_until_tty_matches("2", "[Pp]assword for kirios", timeout=30)
private_password()
machine.wait_for_file("/home/kirios/Documents/sudo-recovered", timeout=60)
machine.wait_for_unit("greetd.service")
machine.send_chars("exit\n")
machine.send_key("ctrl-alt-f1")
greeter()

# A disk-backed reboot preserves the runtime credential and app-created files,
# but never enters a desktop until the user authenticates again.
old_boot = machine.succeed("cat /proc/sys/kernel/random/boot_id").strip()
machine.reboot()
machine.wait_for_unit("greetd.service")
machine.wait_until_succeeds("test \"$(cat /proc/sys/kernel/random/boot_id)\" != " + shlex.quote(old_boot), timeout=120)
greeter()
session_pid = login()
machine.succeed(user("test -d ~/Documents/created-in-thunar; grep -qx terminal-ready ~/Documents/terminal-ready; grep -qx tty-recovery ~/Documents/tty-recovery; grep -qx sudo-recovered ~/Documents/sudo-recovered"))
# Session readiness precedes the first shell frame in the software-rendered VM.
machine.wait_for_unit("kirios-shell.service", user="kirios")
machine.wait_until_succeeds(app("hyprctl -j layers | jq -e '[.[][][][]? | objects | select(.namespace? == \"kirios-panel\")] | length == 1'"), timeout=45)
machine.sleep(2)
machine.screenshot("05-reboot-login")
machine.send_key("meta_l-shift-e")
greeter(session_pid)

for name in ["systeminfo.txt", "eglinfo.txt", "clients.json"]:
    machine.copy_from_machine("/home/kirios/" + name)
evidence = {
    "schemaVersion": 1,
    "passed": True,
    "architecture": "x86_64-linux",
    "boot": "QEMU/KVM UEFI with Limine; no direct kernel boot",
    "instrumentedTestVm": True,
    "freshIsoInstallationTested": False,
    "tests": [
        "locked initial account; runtime-only password; wrong greeter password rejected",
        "greetd/tuigreet password login starts one UWSM Hyprland session",
        "product Foot binding creates user-owned file",
        "product Thunar binding and GUI folder creation",
        "product Firefox binding renders a local HTML page with network disabled",
        "product logout returns to password greeter and stops idle service",
        "SIGKILL compositor returns to greeter without automatic session relaunch",
        "password login succeeds after compositor failure",
        "TTY2 password login works with greetd stopped; password sudo restarts greeter",
        "UEFI reboot preserves runtime credential and user files; requires fresh greeter login",
        "reboot login starts one Kiri Shell panel before its rendered framebuffer capture",
    ],
    "limitations": [
        "Test driver root control channel and shared Nix store are instrumentation",
        "Text greeter, not a compositor-dependent graphical login screen",
        "Virtio/llvmpipe only; physical GPU and ARM graphics unqualified",
        "Fresh ISO desktop integration and Secure Boot remain pending; detailed Kiri Shell interactions have a separate check",
    ],
}
Path(machine.out_dir, "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n")
password = ""
machine.shutdown()
