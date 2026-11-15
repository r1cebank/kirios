"""Fresh ISO -> offline fixed-disk install -> detached password desktop.

Reuse only the console transport/observations from M1; no installed test agent,
SSH, autologin, shared host store or runtime product fault switch is introduced.
"""
import argparse
import base64
import importlib.util
import io
import json
import math
import os
from pathlib import Path
import re
import secrets
import shlex
import shutil
import socket
import struct
import subprocess
import tempfile
import time
import wave

from PIL import Image
import lz4.block
from console_frame import decode_frame

spec = importlib.util.spec_from_file_location("kirios_install_iso", Path(__file__).with_name("install-iso.py"))
legacy = importlib.util.module_from_spec(spec)
spec.loader.exec_module(legacy)


def qmp(command, arguments=None):
    # Never log requests: keyboard input includes the runtime-only password.
    with socket.socket(socket.AF_UNIX) as connection:
        connection.settimeout(30)
        connection.connect("qmp")
        with connection.makefile("rwb") as stream:
            def receive():
                line = stream.readline(1048577)
                if not line or len(line) > 1048576:
                    raise RuntimeError("Invalid QMP reply")
                return json.loads(line)
            assert "QMP" in receive()
            for request in [{"execute": "qmp_capabilities", "id": 1},
                            {"execute": command, "arguments": arguments or {}, "id": 2}]:
                stream.write(json.dumps(request).encode() + b"\n")
                stream.flush()
                for _ in range(128):
                    reply = receive()
                    if reply.get("id") == request["id"]:
                        if "return" not in reply or "error" in reply:
                            raise RuntimeError("Disposable VM QMP request failed")
                        break
                else:
                    raise RuntimeError("Missing QMP reply")
            return reply["return"]


def key(*codes):
    qmp("send-key", {"keys": [{"type": "qcode", "data": c} for c in codes], "hold-time": 20})
    time.sleep(0.06)


def type_letters(value):
    assert value.isascii() and value.islower() and value.isalpha()
    for letter in value:
        key(letter)
    key("ret")


def user(command):
    return "sudo -u kirios -H env XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus bash -lc " + shlex.quote(command)


def app(command):
    return user("systemd-run --user --wait --pipe --collect --quiet " + command)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ["iso", "qemu", "firmware", "variables", "mkfs", "output"]:
        parser.add_argument("--" + field, type=Path, required=True)
    args = parser.parse_args()
    assert os.uname().sysname == "Linux" and os.uname().machine == "x86_64"
    args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    evidence = {"schemaVersion": 1, "passed": False, "system": "x86_64-linux",
                "freshIsoInstallationTested": True, "sharedHostStore": False,
                "installedTestAgent": False, "credentialsExported": False,
                "secureBootSupported": False, "isoSha256": legacy.digest(args.iso),
                "firmwareSha256": legacy.digest(args.firmware), "boots": {}, "sessions": {},
                "offlineInstallationPassed": False, "detachedRebootPassed": False,
                "previousGenerationBootPassed": False, "installedGenerations": {}}
    password = "".join(secrets.choice("abcdefghijklmnopqrstuvwxyz") for _ in range(28))
    with tempfile.TemporaryDirectory(prefix="kid-", dir=os.environ.get("TMPDIR")) as temporary:
        folder = Path(temporary).resolve()
        os.chdir(folder)
        shutil.copyfile(args.variables, "vars.fd")
        for name, size in [("target.raw", 16 << 30), ("sentinel.raw", 128 << 20)]:
            with open(name, "wb") as stream:
                stream.truncate(size)
        subprocess.run([str(args.mkfs), "-F", "-q", "sentinel.raw"], check=True)
        sentinel = legacy.digest(Path("sentinel.raw"))
        evidence["sentinelSha256Before"] = sentinel
        console = None
        consoles = []

        def binary(command):
            # Frame stdout after command completion so serial stderr cannot
            # interleave a diagnostic into the middle of the encoded payload.
            data = console.command("kirios_payload=$(" + command + " | base64 -w0); printf '\\nKIRIOS_BINARY=%s\\n' \"$kirios_payload\"")
            return decode_frame(data)

        def value(command):
            return json.loads(binary(command))

        def until(command, seconds=90):
            console.command("for _ in $(seq 1 " + str(seconds) + "); do if " + command + "; then exit 0; fi; sleep 1; done; exit 1", timeout=seconds + 20)

        def state(target):
            return value(app("quickshell --config kirios ipc call " + target + " state"))

        def wait_state(target, predicate):
            deadline = time.monotonic() + 45
            while time.monotonic() < deadline:
                observed = state(target)
                if predicate(observed):
                    return observed
                time.sleep(1)
            raise RuntimeError("Shell surface did not reach expected state")

        def capture(name):
            # Original VM framebuffer; lossless encoding only, no visual edits.
            ppm = str(folder / (name + ".ppm"))
            qmp("screendump", {"filename": ppm})
            with Image.open(ppm) as image:
                assert image.width >= 1024 and image.height >= 768
                image.save(args.output / (name + ".png"))
            Path(ppm).unlink()

        def boot(name, live=False):
            nonlocal console
            print(json.dumps({"boot": name, "isoAttached": live, "networkAttached": False}), flush=True)
            for endpoint in ["qmp", "serial"]:
                Path(endpoint).unlink(missing_ok=True)
            command = [str(args.qemu), "-machine", "q35,accel=kvm,dump-guest-core=off", "-cpu", "host", "-m", "4096", "-smp", "4",
                       "-qmp", "unix:qmp,server=on,wait=off", "-display", "none", "-monitor", "none",
                       "-serial", "unix:serial,server=on,wait=off", "-no-reboot", "-vga", "virtio",
                       "-device", "intel-hda", "-device", "hda-duplex,audiodev=kirios_audio",
                       "-audiodev", "driver=none,id=kirios_audio", "-nic", "none",
                       "-drive", f"if=pflash,format=raw,unit=0,readonly=on,file={args.firmware}",
                       "-drive", "if=pflash,format=raw,unit=1,file=vars.fd", "-device", "virtio-scsi-pci,id=scsi0",
                       "-drive", "if=none,id=disk0,format=raw,file=target.raw",
                       "-device", "scsi-hd,bus=scsi0.0,drive=disk0,scsi-id=0,serial=KIRIOS_TARGET_01",
                       "-drive", "if=none,id=disk1,format=raw,file=sentinel.raw"]
            if live:
                # Pinned QEMU's AHCI ATAPI path crashed before kernel boot.
                # Match the qualified ARM optical transport; target is separate.
                command += ["-device", "virtio-scsi-pci,id=cdscsi",
                            "-drive", f"if=none,id=iso,format=raw,media=cdrom,readonly=on,file={args.iso}",
                            "-device", "scsi-cd,bus=cdscsi.0,drive=iso,bootindex=1"]
            else:
                command += ["-boot", "order=c"]
            evidence["boots"][name] = {"isoAttached": live, "networkAttached": False, "qemuArgv": command}
            console = legacy.Console(command, Path("."), args.output / (name + ".serial.log"), password)
            consoles.append(console)
            console.guest_script = lambda text: text.replace("@PLAN_FIXTURE@", "valid-desktop.json").replace("@EFI_BINARY@", "BOOTX64.EFI").replace("@TARGET_HASH@", "sha256sum /dev/sda")
            if live:
                try:
                    console.login_live()
                except RuntimeError:
                    # No credential has been sent in this phase. Preserve the
                    # actual firmware framebuffer and CPU state before cleanup.
                    evidence["liveBootQemuReturnCode"] = console.process.poll()
                    try:
                        evidence["liveBootFailureStatus"] = qmp("query-status")
                        capture("00-live-boot-failure")
                        registers = qmp("human-monitor-command", {"command-line": "info registers"})
                        (args.output / "00-live-boot-failure-registers.txt").write_text(registers)
                    except (OSError, RuntimeError, TimeoutError) as error:
                        evidence["liveBootDiagnosticError"] = type(error).__name__
                    raise
            else:
                console.login_installed(password)
            legacy.attach_sentinel()
            until('udevadm settle; test "$(lsblk -dn -o SERIAL /dev/sda | xargs)" = KIRIOS_TARGET_01 && test "$(lsblk -dn -o SERIAL /dev/sdb | xargs)" = KIRIOS_SENTINEL')
            console.command('test -z "$(ip -4 route show default)"')

        def login(name):
            print(json.dumps({"passwordLogin": name}), flush=True)
            until("pgrep -u greeter -x tuigreet >/dev/null")
            console.command(user("! systemctl --user is-active --quiet graphical-session.target"))
            key("ctrl", "alt", "f1")
            type_letters("kirios")
            # Read only the already rendered text prompt, before sending a secret.
            until("grep -aqF Password /dev/vcs1", 30)
            type_letters(password)
            until(user("systemctl --user is-active --quiet graphical-session.target"), 120)
            until(user("systemctl --user is-active --quiet kirios-shell.service"))
            wait_state("welcome", lambda s: "open" in s)
            until(app("hyprctl -j monitors >/dev/null"))
            errors = value(app("hyprctl -j configerrors"))
            assert not any(error.strip() for error in errors)
            instances = value(app("hyprctl -j instances"))
            assert len(instances) == 1
            evidence["sessions"][name] = {"compositorPid": instances[0]["pid"], "passwordGreeter": True,
                                          "status": value(user("kirictl status --json"))}
            return instances[0]["pid"]

        def browser_tabs(required_url):
            # Decode the browser's own session checkpoint outside the guest.
            # No browser automation/debug service is added to the product.
            command = user("set -euo pipefail; find \"$HOME\" -xdev -path '*/sessionstore-backups/recovery.jsonlz4' -type f -print0 -quit | xargs -0 -r cat")
            deadline = time.monotonic() + 60
            while time.monotonic() < deadline:
                encoded = binary(command)
                if encoded.startswith(b"mozLz40\0"):
                    checkpoint = json.loads(lz4.block.decompress(encoded[8:]))
                    urls = [tab["entries"][tab["index"] - 1]["url"] if tab.get("entries") else "about:blank"
                            for window in checkpoint["windows"] for tab in window["tabs"]
                            if not tab.get("entries") or tab.get("index", 0) > 0]
                    if required_url in urls:
                        return urls
                time.sleep(2)
            raise RuntimeError("Firefox did not publish its session checkpoint")

        def audio(name):
            print(json.dumps({"virtualAudio": name}), flush=True)
            # A real PCM stream reaches the virtual graph; host backend discards
            # samples. This never claims audible physical-device qualification.
            console.command(user("systemctl --user start pipewire.service pipewire-pulse.service wireplumber.service"))
            until(app("wpctl status -n | grep -q alsa_output"))
            stream = io.BytesIO()
            with wave.open(stream, "wb") as wav:
                wav.setparams((1, 2, 8000, 0, "NONE", "not compressed"))
                wav.writeframes(b"".join(struct.pack("<h", int(1000 * math.sin(2 * math.pi * 400 * i / 8000))) for i in range(8000)))
            encoded = base64.b64encode(stream.getvalue()).decode()
            console.command(user("printf %s " + shlex.quote(encoded) + " | base64 -d > ~/kirios-test.wav"))
            console.command(app("pw-play /home/kirios/kirios-test.wav"), timeout=60)
            console.command(user("rm ~/kirios-test.wav"))
            audio_pid = value(user("systemctl --user show pipewire.service -p MainPID --value"))
            assert isinstance(audio_pid, int) and audio_pid > 0
            console.command('if grep -Fq libpipewire-module-x11-bell.so /proc/' + str(audio_pid) + '/maps; then exit 1; else test $? = 1; fi')
            evidence["sessions"][name]["x11BellAdapterAbsent"] = True
            report = console.command(user("systemctl --user show pipewire.service pipewire-pulse.service wireplumber.service -p Id -p ActiveState -p Result; wpctl status -n"))
            evidence["sessions"][name]["virtualAudioPlaybackPassed"] = True
            (args.output / (name + "-audio.txt")).write_bytes(report)
            (args.output / (name + "-audio-journal.txt")).write_bytes(console.command(user("journalctl --user -b -u pipewire.service -u pipewire-pulse.service -u wireplumber.service --no-pager -o cat")))
            journal = console.command(user("journalctl --user -b -u kirios-shell.service --no-pager -o cat"))
            (args.output / (name + "-shell.txt")).write_bytes(journal)
            assert all(error not in journal for error in [b"Failed to load configuration", b"ReferenceError", b"TypeError"])

        def greeter(pid):
            until("! test -d /proc/" + str(pid))
            until("pgrep -u greeter -x tuigreet >/dev/null")
            console.command(user("! systemctl --user is-active --quiet graphical-session.target; ! systemctl --user is-active --quiet kirios-shell.service"))

        def installed(generation):
            console.command(legacy.VERIFY + '\ntest "$(cat /etc/kirios/generation)" = ' + generation)
            record = value("cat /var/lib/kirios/installation.json")
            console.command('test "$(readlink -f /run/current-system)" = ' + shlex.quote(record["recoverySystem" if generation == "initial-recovery" else "currentSystem"]))
            evidence["installedGenerations"][generation] = record
            return record

        def hashes():
            data = console.command(user("sha256sum ~/.config/kirios/preferences.json ~/.local/state/kirios/welcome.json"))
            return re.findall(rb"\b([a-f0-9]{64})  ", data)

        try:
            boot("offline-install", live=True)
            prepared = console.command(legacy.PREPARE)
            exported = re.search(rb"KIRIOS_SOURCE_JSON=([^\r\n]+)", prepared)
            evidence["sourceMetadata"] = json.loads(base64.b64decode(exported.group(1)))
            assert evidence["sourceMetadata"]["installerStage"] == "M2-desktop-vm"
            console.command("jq '.target.hostProfile=\"vm-test\" | .features.desktop=false' /tmp/kirios-install-plan.json > /tmp/kirios-console-plan.json")
            console.command("kirios-setup --install-vm-plan /tmp/kirios-console-plan.json </dev/tty && exit 1 || test $? = 3", root=False)
            console.command('test ! -e /run/kirios-installer/format-attempted.json; test "$(sha256sum /dev/sda | cut -d\' \' -f1)" = "$(cat /run/kirios-installer/target-before.sha256)"')
            for action in ["mismatch", "wrong", "correct"]:
                print(json.dumps({"installationCase": action}), flush=True)
                console.clear()
                console.send("kirios-setup --install-vm-plan /tmp/kirios-install-plan.json; rc=$?; printf '\\nKIRIOS_INSTALL_EXIT=%s\\n' \"$rc\"")
                ready = console.wait(re.compile(rb"New kirios password|KIRIOS_INSTALL_EXIT=(\d+)\r?\n"), 630)
                if ready.group(1) is not None:
                    raise RuntimeError("Desktop installation preparation refused")
                console.send(password)
                console.wait(b"Repeat password (hidden):", 30)
                console.send(password + "different" if action == "mismatch" else password)
                if action != "mismatch":
                    console.wait(b"VM install confirmation", 30)
                    phrase = re.findall(rb"Type exactly: (INSTALL-VM [^\r\n]+)", console.received)[-1].decode()
                    console.send(phrase if action == "correct" else "wrong")
                result = console.wait(re.compile(rb"\r?\nKIRIOS_INSTALL_EXIT=(\d+)\r?\n"), 810)
                console.wait(re.compile(rb"\[.*@.*[\]$#] "), 15)
                assert int(result.group(1)) == (0 if action == "correct" else 7)
                if action != "correct":
                    console.command('test ! -e /run/kirios-installer/format-attempted.json; test "$(sha256sum /dev/sda | cut -d\' \' -f1)" = "$(cat /run/kirios-installer/target-before.sha256)"')
            evidence["negativeCasesNoWrites"] = True
            evidence["consoleProfileRefused"] = True
            console.command(r'''
root=/mnt/kirios-secret-audit
mkdir "$root"
mount -t btrfs -o ro,rescue=nologreplay,subvol=@root /dev/sda2 "$root"
awk -F: '$1 == "kirios" {print $2}' "$root/etc/shadow" > /run/kirios-installer/hash-pattern
chmod 0600 /run/kirios-installer/hash-pattern
test -s /run/kirios-installer/hash-pattern
if grep -Fq -f /run/kirios-installer/hash-pattern /run/kirios-installer/install.log /run/kirios-installer/format.log /run/kirios-installer/install-journal.jsonl "$root/var/lib/kirios/install-journal.jsonl"; then exit 1; else test $? = 1; fi
rm /run/kirios-installer/hash-pattern
umount "$root"
rmdir "$root"
''')
            evidence["passwordHashAbsentFromInstallerLogs"] = True
            journal = console.command("printf 'KIRIOS_JOURNAL_JSON='; base64 -w0 /run/kirios-installer/install-journal.jsonl; printf '\\n'")
            evidence["completedJournal"] = legacy.decode_journal(journal)
            assert evidence["completedJournal"][-1]["stage"] == "completed"
            evidence["offlineInstallationPassed"] = True
            assert legacy.digest(Path("sentinel.raw")) == sentinel
            console.poweroff()
            console = None

            boot("first-boot")
            installed("installed")
            assert value("cat /etc/firefox/policies/policies.json")["policies"]["DisableTelemetry"] is True
            evidence["browserTelemetryDisabledByPolicy"] = True
            bell = value("cat /etc/pipewire/pipewire.conf.d/90-kirios-x11-bell.conf")
            assert bell["context.properties"]["module.x11.bell"] is False
            evidence["x11BellDisabledByConfiguration"] = True
            console.command(r'''install -m 0700 -d /run/kirios-secret-check; cut -d: -f2 /etc/shadow | grep '^\$6\$' > /run/kirios-secret-check/pattern; test -s /run/kirios-secret-check/pattern; chmod 0600 /run/kirios-secret-check/pattern; if grep -rFl --binary-files=text -f /run/kirios-secret-check/pattern /nix/store >/run/kirios-secret-check/leaks; then exit 1; else test $? = 1; fi; rm /run/kirios-secret-check/pattern''', timeout=240)
            evidence["passwordHashAbsentFromTargetStore"] = True
            assert value(user("kirictl welcome get --json"))["data"]["pending"] is True
            capture("01-password-greeter")
            pid = login("first-login")
            (args.output / "compositor-systeminfo.txt").write_bytes(console.command(app("hyprctl systeminfo")))
            wait_state("welcome", lambda s: s["open"] and s["diagnostic"] is not None)
            assert state("welcome")["diagnostic"]["observed"]["network"] == "offline"
            capture("02-offline-welcome")
            # Actual mouse Finish, using compositor coordinates and QMP buttons.
            monitors = value(app("hyprctl -j monitors"))
            width = monitors[0]["width"]
            console.command(app("hyprctl dispatch movecursor " + str(width // 2 + 260) + " 668"))
            time.sleep(0.3)
            qmp("input-send-event", {"events": [{"type": "btn", "data": {"down": True, "button": "left"}}]})
            time.sleep(0.1)
            qmp("input-send-event", {"events": [{"type": "btn", "data": {"down": False, "button": "left"}}]})
            wait_state("welcome", lambda s: not s["open"])
            assert value(user("kirictl welcome get --json"))["data"]["dismissal"] == "completed"
            print(json.dumps({"welcomeFinishPassed": True}), flush=True)
            console.command(user("kirictl preferences set accent teal --json; kirictl preferences set wallpaper plain --json; mkdir -p ~/Documents; printf '<title>KiriOS offline page</title><h1>KiriOS offline desktop</h1>' > ~/Documents/kirios-offline.html"))
            wait_state("appearance", lambda s: s["preferences"]["accent"] == "teal" and s["preferences"]["wallpaper"] == "plain")
            original_hashes = hashes()
            assert len(original_hashes) == 2
            key("meta_l", "ret")
            until(app("hyprctl -j clients | grep -qi foot"))
            # A command entered through the real terminal, not the test console.
            for letter in "touch": key(letter)
            key("spc")
            for letter in "terminalproof": key(letter)
            key("ret")
            until("test -f /home/kirios/terminalproof")
            key("meta_l", "e")
            until(app("hyprctl -j clients | grep -qi thunar"))
            key("ctrl", "shift", "n")
            time.sleep(0.5)
            type_letters("folderproof")
            until("test -d /home/kirios/folderproof")
            key("meta_l", "b")
            deadline = time.monotonic() + 120
            while time.monotonic() < deadline:
                clients = value(app("hyprctl -j clients"))
                if {"foot", "thunar", "firefox"} <= {c["class"].lower() for c in clients}:
                    break
                time.sleep(2)
            else:
                raise RuntimeError("Offline applications did not map")
            time.sleep(18)
            local_url = "file:///home/kirios/Documents/kirios-offline.html"
            console.command(app("firefox --new-window " + local_url))
            time.sleep(5)
            clients = value(app("hyprctl -j clients"))
            assert any("KiriOS offline page" in c["title"] for c in clients)
            # A real local page forces a checkpoint even when the original
            # blank tab has no history. Preserve and inspect all startup tabs.
            evidence["browserCheckpointUrls"] = browser_tabs(local_url)
            evidence["browserFirstRunUrls"] = [url for url in evidence["browserCheckpointUrls"] if url != local_url]
            assert evidence["browserFirstRunUrls"] and sum(c["class"].lower() == "firefox" for c in clients) >= 2
            print(json.dumps({"browserCheckpointObserved": True}), flush=True)
            evidence["offlineApplicationClasses"] = sorted({c["class"] for c in clients})
            evidence["browserWindowTitles"] = [c["title"] for c in clients if c["class"].lower() == "firefox"]
            capture("03-offline-applications")
            audio("first-login")
            # End the serial login too: otherwise it keeps the user manager and
            # audio services alive and masks last-session shutdown failures.
            manager_before = value("systemctl show user@1000.service -p MainPID --value")
            assert isinstance(manager_before, int) and manager_before > 0
            console.clear()
            console.send("exit")
            console.wait(b"kirios-vm login:", 60)
            key("meta_l", "shift", "e")
            time.sleep(20)  # logind's pinned default UserStopDelaySec is 10 s.
            console.login_installed(password)
            manager_after = value("systemctl show user@1000.service -p MainPID --value")
            assert isinstance(manager_after, int) and manager_after > 0
            assert manager_before != manager_after
            evidence["lastSessionUserManagerRestarted"] = True
            greeter(pid)
            pid = login("after-logout")
            audio("after-logout")
            assert not state("welcome")["open"] and hashes() == original_hashes
            console.command("kill -KILL " + str(pid))
            greeter(pid)
            pid = login("after-compositor-failure")
            audio("after-compositor-failure")
            assert not state("welcome")["open"] and hashes() == original_hashes
            capture("04-recovered-desktop")
            journal = console.command(user("journalctl --user -b -u pipewire.service -u pipewire-pulse.service -u wireplumber.service --no-pager -o cat"))
            (args.output / "audio-session-journal.txt").write_bytes(journal)
            evidence["audioJournalHasCrash"] = bool(re.search(rb"status=11/SEGV|code=dumped|segmentation fault", journal, re.I))
            if evidence["audioJournalHasCrash"]:
                # Textual stack information only; never export a memory dump.
                (args.output / "audio-crash-info.txt").write_bytes(console.command("journalctl -b -t systemd-coredump COREDUMP_COMM=pipewire --no-pager -o cat"))
            key("meta_l", "shift", "e")
            greeter(pid)
            # Independent physical-console PAM login while greetd is stopped.
            console.command("systemctl stop greetd.service")
            key("ctrl", "alt", "f2")
            until("grep -aqF 'login:' /dev/vcs2", 30)
            type_letters("kirios")
            until("grep -aqF Password /dev/vcs2", 30)
            type_letters(password)
            until("grep -aqF 'kirios@kirios-vm' /dev/vcs2", 30)
            # Type only a fixed, non-secret marker; prove this TTY received it.
            for letter in "touch": key(letter)
            key("spc")
            for letter in "ttyproof": key(letter)
            key("ret")
            until("test -f /home/kirios/ttyproof")
            evidence["ttyRecoveryPassed"] = True
            console.command("systemctl start greetd.service")
            console.poweroff()
            console = None

            boot("offline-reboot")
            installed("installed")
            pid = login("after-detached-reboot")
            assert hashes() == original_hashes and not state("welcome")["open"]
            audio("after-detached-reboot")
            evidence["detachedRebootPassed"] = True
            capture("05-after-detached-reboot")
            key("meta_l", "shift", "e")
            greeter(pid)
            console.command("grep -q '^//Generation 1' /boot/limine/limine.conf; sed -i 's/^default_entry: 2$/default_entry: 3/' /boot/limine/limine.conf; grep -q '^default_entry: 3$' /boot/limine/limine.conf; sync")
            console.poweroff()
            console = None

            boot("previous-generation")
            installed("initial-recovery")
            pid = login("previous-generation")
            assert hashes() == original_hashes and not state("welcome")["open"]
            audio("previous-generation")
            evidence["previousGenerationBootPassed"] = True
            capture("06-previous-generation")
            key("meta_l", "shift", "e")
            greeter(pid)
            console.poweroff()
            console = None
            evidence["sentinelSha256After"] = legacy.digest(Path("sentinel.raw"))
            assert evidence["sentinelSha256After"] == sentinel
            evidence["preferenceAndReceiptHashes"] = [v.decode() for v in original_hashes]
            assert not evidence["audioJournalHasCrash"], "User audio service crashed across desktop sessions"
            # Pinned HomePage.sys.mjs maps about:blank to this local chrome page.
            assert all(url in {"about:blank", "about:newtab", "chrome://browser/content/blanktab.html"} for url in evidence["browserFirstRunUrls"]), "Unexpected browser first-run navigation"
            evidence["passed"] = True
        finally:
            try:
                if console is not None:
                    console.close()
            finally:
                evidence["credentialEchoDetected"] = any(c.credential_echo_detected for c in consoles)
                (args.output / "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n")
    print(json.dumps({"passed": evidence["passed"], "audioJournalHasCrash": evidence.get("audioJournalHasCrash")}))


if __name__ == "__main__":
    main()
