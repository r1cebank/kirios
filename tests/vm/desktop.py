"""Native x86 UEFI desktop integration test; executed by the NixOS test driver."""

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
machine.wait_for_unit("multi-user.target")
machine.wait_for_unit("home-manager-kirios.service")
machine.wait_until_tty_matches("1", "login:")
machine.succeed("test -d /sys/firmware/efi; test -s /boot/EFI/BOOT/BOOTX64.EFI")
machine.succeed("grep -q 'protocol: linux' /boot/limine/limine.conf")
drm = json.loads(machine.succeed("python3 -c " + shlex.quote(
    "import json,re; from pathlib import Path; "
    "cards=[{'node':str(Path('/dev/dri')/p.name),"
    "'driver':(p/'device/driver').resolve().name} "
    "for p in Path('/sys/class/drm').glob('card*') if re.fullmatch(r'card[0-9]+',p.name)]; "
    "print(json.dumps({'cards':cards,'renderNodes':[str(p) for p in Path('/dev/dri').glob('renderD*')]}))"
)))
print("DRM observation: " + json.dumps(drm))
# DRM's device parent can be the PCI transport rather than the virtio child.
virtio_cards = [card for card in drm["cards"] if card["driver"] in {"virtio-pci", "virtio_gpu"}]
assert len(virtio_cards) == 1, "Unexpected VM graphics device: " + json.dumps(drm)
machine.succeed("test -d /sys/module/virtio_gpu; test -c " + shlex.quote(virtio_cards[0]["node"]))
machine.fail("systemctl is-active display-manager.service")
machine.fail("systemctl is-active sshd.service")

# Provision a random test password entirely at runtime. Neither plaintext nor
# shadow hash is a Nix value, command argument, keyboard log or exported file.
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
assert code == 0 and len(password) == 24, "Runtime test credential unavailable"


def private_password():
    for character in password:
        machine.send_key(character, log=False)
    machine.send_key("ret", log=False)


machine.send_chars("kirios\n")
machine.wait_until_tty_matches("1", "Password:")
private_password()
machine.wait_until_tty_matches("1", "kirios@")


def start_session():
    machine.send_chars("uwsm start -F -- /run/current-system/sw/bin/Hyprland > /tmp/kirios-session.log 2>&1\n")
    try:
        machine.wait_until_succeeds(user("systemctl --user is-active graphical-session.target"), timeout=120)
    except Exception:
        for command in ["cat /tmp/kirios-session.log", user("journalctl --user -b -n 120 --no-pager")]:
            _, diagnostic = machine.execute(command)
            print(diagnostic)
        raise
    machine.wait_until_succeeds(app("hyprctl -j monitors | jq -e 'length == 1'"), timeout=60)
    errors = json.loads(machine.succeed(app("hyprctl -j configerrors")))
    # The pinned compositor represents no errors as [""], not an empty list.
    assert isinstance(errors, list) and all(isinstance(error, str) for error in errors)
    assert not any(error.strip() for error in errors), "Hyprland rejected its config: " + json.dumps(errors)
    assert len(json.loads(machine.succeed(app("hyprctl -j instances")))) == 1
    machine.wait_for_unit("hypridle.service", user="kirios")


start_session()
machine.succeed(user("! systemctl --user is-active hyprland-session.target"))
machine.succeed(app("hyprctl systeminfo > /home/kirios/systeminfo.txt"))
machine.succeed(app("eglinfo -B -p wayland > /home/kirios/eglinfo.txt"))
machine.succeed(app("wl-copy --clear"))
# Keep the selection owner alive: a one-shot systemd service would kill the
# default wl-copy background child when that service exits.
machine.succeed(user("systemd-run --user --collect --quiet --unit=kirios-test-clipboard sh -c 'printf kirios-clipboard-test | wl-copy --foreground'"))
machine.wait_until_succeeds(app("wl-paste --no-newline | grep -qx kirios-clipboard-test"), timeout=30)
machine.succeed(user("systemctl --user stop kirios-test-clipboard.service"))

# Start a real terminal using the product key binding, then a real X11 client.
machine.send_key("meta_l-ret")
machine.wait_until_succeeds(app("hyprctl -j clients | jq -e 'any(.[]; .class == \"foot\")'"))
machine.succeed(app("hyprctl dispatch exec 'uwsm app -- xmessage -name kirios-xwayland -buttons OK:0 KiriOS-Xwayland'"))
machine.wait_until_succeeds(app("hyprctl -j clients | jq -e 'any(.[]; .xwayland == true)'"))
machine.succeed(app("xdpyinfo | grep -q XWAYLAND"))

# Activation and implementations must work on the session D-Bus.
machine.succeed(app("gdbus introspect --session --dest org.freedesktop.portal.Desktop --object-path /org/freedesktop/portal/desktop | grep -q org.freedesktop.portal.Screenshot"))
machine.wait_for_unit("xdg-desktop-portal.service", user="kirios")
machine.wait_for_unit("xdg-desktop-portal-hyprland.service", user="kirios")
machine.succeed(user("systemctl --user start xdg-desktop-portal-gtk.service"))
machine.wait_for_unit("xdg-desktop-portal-gtk.service", user="kirios")

for unit in ["pipewire.service", "pipewire-pulse.service", "wireplumber.service"]:
    machine.succeed(user("systemctl --user start " + unit))
    machine.wait_for_unit(unit, user="kirios")
machine.wait_until_succeeds(app("wpctl status -n | grep -q alsa_output"), timeout=60)
machine.succeed(app("wpctl status -n > /home/kirios/audio.txt"))
machine.succeed(app("grim /home/kirios/desktop.png"))
machine.succeed("test -s /home/kirios/desktop.png")
machine.screenshot("01-desktop")

# Lock via logind/hypridle, reject a wrong password, then unlock through PAM.
machine.succeed(app("loginctl lock-session"))
machine.wait_until_succeeds("pgrep -u kirios -x hyprlock")
machine.wait_until_succeeds(app("hyprctl -j locked | jq -e .locked"))
machine.sleep(2)
machine.screenshot("02-locked")
machine.send_chars("incorrect-password\n")
machine.sleep(3)
machine.succeed("pgrep -u kirios -x hyprlock")
assert json.loads(machine.succeed(app("hyprctl -j locked")))["locked"]
private_password()
machine.wait_until_fails("pgrep -u kirios -x hyprlock", timeout=30)
assert not json.loads(machine.succeed(app("hyprctl -j locked")))["locked"]

# Exercise the unchanged five-minute policy, rather than shortening its config.
idle_start = time.monotonic()
machine.wait_until_succeeds("pgrep -u kirios -x hyprlock", timeout=330)
assert time.monotonic() - idle_start >= 285, "Unexpected early lock"
machine.wait_until_succeeds(app("hyprctl -j locked | jq -e .locked"))
private_password()
machine.wait_until_fails("pgrep -u kirios -x hyprlock", timeout=30)
assert not json.loads(machine.succeed(app("hyprctl -j locked")))["locked"]
machine.succeed(app("hyprctl dispatch dpms off"))
machine.succeed(app("hyprctl dispatch dpms on"))

# Stop and restart via the actual user session. No compositor autostart loop.
machine.succeed(user("uwsm stop"))
machine.wait_until_fails(user("systemctl --user is-active graphical-session.target"))
machine.wait_until_fails("pgrep -u kirios -x hypridle")
machine.wait_until_tty_matches("1", "kirios@")
machine.send_key("ctrl-alt-f2")
machine.wait_until_tty_matches("2", "login:")
machine.send_chars("kirios\n")
machine.wait_until_tty_matches("2", "Password:")
private_password()
machine.wait_until_tty_matches("2", "kirios@")
machine.send_chars("printf kirios-tty-recovery > /home/kirios/tty-recovery\n")
machine.wait_for_file("/home/kirios/tty-recovery")
machine.screenshot("03-tty-recovery")
machine.send_chars("exit\n")
machine.send_key("ctrl-alt-f1")
start_session()
machine.succeed(user("uwsm stop"))
machine.wait_until_fails(user("systemctl --user is-active graphical-session.target"))

for name in ["systeminfo.txt", "eglinfo.txt", "audio.txt", "desktop.png"]:
    machine.copy_from_machine("/home/kirios/" + name)
evidence = {
    "schemaVersion": 1,
    "passed": True,
    "architecture": "x86_64-linux",
    "boot": "QEMU/KVM UEFI with Limine; no direct kernel boot",
    "graphics": "virtio VGA; renderer details in systeminfo.txt and eglinfo.txt",
    "drm": drm,
    "instrumentedTestVm": True,
    "freshIsoInstallationTested": False,
    "tests": [
        "UWSM owns graphical session without HM session target",
        "Hyprland configuration accepted and monitor rendered",
        "product terminal binding and Xwayland client mapped",
        "clipboard round trip and grim screenshot",
        "session D-Bus portal activation with Hyprland and GTK backends",
        "PipeWire, Pulse compatibility and WirePlumber with virtual HDA sink",
        "logind lock via hypridle, wrong password refused, PAM unlock",
        "unchanged five-minute idle policy locks and PAM unlocks; DPMS requests succeed",
        "session stop removes idle service; session starts again",
        "TTY2 password login and recovery command",
    ],
    "limitations": [
        "Test-only root control channel; console login uses runtime password",
        "Virtual audio backend discards samples; no physical playback claim",
        "No greeter, Quickshell, physical GPU, ARM graphics or Secure Boot qualification",
        "Ten-minute display-off timer, suspend/resume and portal screen sharing not yet exercised",
    ],
}
Path(machine.out_dir, "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n")
password = ""
machine.shutdown()
