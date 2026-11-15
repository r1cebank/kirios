"""Actual ISO installation, detached Limine generations and rescue repair.

Only new raw target/sentinel files and private firmware variables are attached.
Credentials are generated in harness memory and sent solely at hidden prompts.
No test account, autologin, host share or SSH backdoor is added to the target.
"""
import argparse
import base64
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import selectors
import shutil
import socket
import subprocess
import tempfile
import time

from qmp import attach_sentinel


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1048576), b""):
            h.update(chunk)
    return h.hexdigest()


def decode_journal(data):
    exported = re.search(rb"KIRIOS_JOURNAL_JSON=([^\r\n]+)", data)
    records = [json.loads(line) for line in base64.b64decode(exported.group(1)).splitlines()]
    allowed = {"schemaVersion", "sequence", "stage", "binding", "filesystems", "errorExit"}
    stages = {"request-started", "closures-verification-started", "closures-verified", "review-started",
              "consent-verified", "format-started", "format-verified", "install-started", "mounts-verified",
              "recovery-install-started", "recovery-installed", "current-install-started", "current-installed",
              "credentials-started", "credentials-installed", "installation-verified", "installation-failed",
              "cleanup-failed", "completed", "failed"}
    assert 0 < len(records) <= 256
    for sequence, record in enumerate(records, 1):
        assert set(record) <= allowed and record["schemaVersion"] == 1 and record["sequence"] == sequence
        assert record["stage"] in stages
        if "binding" in record:
            assert set(record["binding"]) == {"planSha256", "sourceNarHash", "lockSha256", "formatScriptSha256", "installScriptSha256"}
        if "filesystems" in record:
            assert set(record["filesystems"]) == {"espUuid", "rootUuid"}
    return records


class Console:
    def __init__(self, command, folder, output, secret):
        self.received = bytearray()
        self.credential_echo_detected = False
        self.secret = secret.encode()
        self.output = output
        self.process = subprocess.Popen(command, cwd=folder, stdout=subprocess.DEVNULL,
                                        stderr=(output.with_suffix(".qemu.log")).open("wb"))
        self.socket = socket.socket(socket.AF_UNIX)
        deadline = time.monotonic() + 20
        while True:
            try:
                self.socket.connect(str(folder / "serial"))
                break
            except (FileNotFoundError, ConnectionRefusedError):
                if self.process.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError("QEMU serial unavailable")
                time.sleep(0.1)
        self.selector = selectors.DefaultSelector()
        self.selector.register(self.socket, selectors.EVENT_READ)

    def send(self, value):
        self.socket.sendall(value.encode() + b"\n")

    def wait(self, marker, timeout=180):
        deadline = time.monotonic() + timeout
        while True:
            plain = re.sub(rb"\x1b\].*?(?:\x07|\x1b\\)", b"", self.received, flags=re.S)
            plain = re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]", b"", plain)
            found = marker.search(plain) if hasattr(marker, "search") else marker in plain
            if found:
                return found
            if time.monotonic() > deadline or self.process.poll() is not None:
                raise RuntimeError("Console did not reach expected stage: " + str(marker))
            for key, _ in self.selector.select(0.5):
                chunk = key.fileobj.recv(65536)
                if not chunk:
                    raise RuntimeError("Console disconnected before expected stage")
                self.received.extend(chunk)

    def clear(self):
        self.save()
        self.received.clear()

    def save(self):
        # Filter even failed terminal-echo tests before writing any raw output.
        leaked = self.secret in self.received
        self.credential_echo_detected |= leaked
        with self.output.open("ab") as log:
            log.write(self.received.replace(self.secret, b"[REDACTED-CREDENTIAL]"))
        self.received.clear()
        if leaked:
            raise RuntimeError("Credential unexpectedly echoed; evidence redacted")

    def command(self, text, root=True, timeout=180):
        text = self.guest_script(text)
        self.clear()
        encoded = base64.b64encode(gzip.compress(("set -euo pipefail\n" + text).encode(), mtime=0)).decode()
        if len(encoded) > 3500:
            raise ValueError("Console payload too long")
        runner = "sudo -n bash" if root else "bash"
        self.send(f"printf %s '{encoded}' | base64 -d | gzip -d | {runner}; rc=$?; printf '\\nKIRIOS_COMMAND_EXIT=%s\\n' \"$rc\"")
        match = self.wait(re.compile(rb"\r?\nKIRIOS_COMMAND_EXIT=(\d+)\r?\n"), timeout)
        if int(match.group(1)) != 0:
            raise RuntimeError("Guest command failed with exit " + match.group(1).decode())
        # Wait for readline to be ready before a new command (not merely its marker).
        self.wait(re.compile(rb"\[.*@.*[\]$#] "), 15)
        return bytes(self.received)

    def login_live(self):
        self.wait(b"(automatic login)", 240)
        self.send("stty -echo; printf '\\nKIRIOS_READY\\n'")
        self.wait(b"\r\nKIRIOS_READY\r\n", 30)
        self.wait(re.compile(rb"\[.*@.*[\]$#] "), 15)

    def login_installed(self, password):
        self.wait(b"kirios-vm login:", 240)
        self.clear()
        self.send("kirios")
        self.wait(b"Password:", 30)
        self.clear()
        self.send(password)
        self.wait(re.compile(rb"\[kirios@kirios-vm.*\$ "), 60)
        self.clear()
        # A repeated login can redraw the prompt before readline accepts input.
        time.sleep(0.1)
        self.send("stty -echo; printf '\\nKIRIOS_READY\\n'")
        self.wait(b"\r\nKIRIOS_READY\r\n", 30)
        self.command("test $(id -u) = 1000; ! sudo -n true", root=False)
        self.clear()
        self.send("sudo -v; printf '\\nKIRIOS_SUDO_READY\\n'")
        self.wait(b"password for kirios:", 30)
        self.send(password)
        self.wait(b"\r\nKIRIOS_SUDO_READY\r\n", 30)
        self.wait(re.compile(rb"\[.*@.*[\]$#] "), 15)

    def poweroff(self):
        self.clear()
        self.send("sudo -n systemctl poweroff")
        deadline = time.monotonic() + 90
        while self.process.poll() is None:
            if time.monotonic() > deadline:
                raise TimeoutError("Poweroff did not finish")
            for key, _ in self.selector.select(0.5):
                chunk = key.fileobj.recv(65536)
                if chunk:
                    self.received.extend(chunk)
        if self.process.returncode != 0:
            raise RuntimeError("Unclean QEMU shutdown")
        self.close()

    def close(self):
        if self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=10)
        self.socket.close()
        self.selector.close()
        self.save()


PREPARE = r'''
trap 'printf "KiriOS fixture preparation failed at line %s\n" "$LINENO" >&2; lsblk -dn -o NAME,SERIAL,SIZE >&2' ERR
test -d /sys/firmware/efi
test "$(findmnt -n -o FSTYPE /)" = tmpfs
test "$(lsblk -dn -o SERIAL /dev/sda | xargs)" = KIRIOS_TARGET_01
test "$(blockdev --getsize64 /dev/sda)" = 17179869184
test "$(lsblk -dn -o SERIAL /dev/sdb | xargs)" = KIRIOS_SENTINEL
jq --slurpfile m /etc/kirios/installer-source.json '.release.sourceNarHash=$m[0].sourceNarHash | .release.flakeLockSha256=$m[0].lockSha256' /etc/kirios/install-source/tests/fixtures/install-plan/@PLAN_FIXTURE@ > /tmp/kirios-install-plan.json
chmod 0644 /tmp/kirios-install-plan.json
@TARGET_HASH@ | cut -d' ' -f1 > /run/kirios-installer/target-before.sha256
printf 'KIRIOS_SOURCE_JSON='
base64 -w0 /etc/kirios/installer-source.json
printf '\n'
'''

VERIFY = r'''
test -d /sys/firmware/efi
test "$(hostname)" = kirios-vm
test "$(findmnt -n -o FSTYPE /)" = btrfs
test "$(findmnt -n -o FSROOT /)" = /@root
test "$(findmnt -n -o FSROOT /home)" = /@home
test "$(findmnt -n -o FSROOT /nix)" = /@nix
test "$(findmnt -n -o FSTYPE /boot)" = vfat
test "$(stat -c %a /boot)" = 700
test -s /boot/EFI/BOOT/@EFI_BINARY@
test -s /etc/nixos/flake.lock
lock=$(sha256sum /etc/nixos/flake.lock | cut -d' ' -f1)
grep -Fq "\"lockSha256\":\"$lock\"" /var/lib/kirios/install-source.json
source_hash=$(nix --extra-experimental-features nix-command --offline hash path --type sha256 --sri /etc/nixos)
grep -Fq "\"sourceNarHash\":\"$source_hash\"" /var/lib/kirios/install-source.json
test "$(stat -c %U /home/kirios)" = kirios
systemctl is-active home-manager-kirios.service
! systemctl is-active --quiet sshd.service
systemctl is-active firewall.service
grep -Eq '^root:[!*]:' /etc/shadow
! grep -q autologin /etc/systemd/system/getty@tty1.service.d/* 2>/dev/null
test "$(stat -c '%U:%a:%h' /var/lib/kirios/install-journal.jsonl)" = root:600:1
printf 'KIRIOS_BOOT_JSON='
base64 -w0 /var/lib/kirios/installation.json
printf '\nKIRIOS_SYSTEM=%s\nKIRIOS_GENERATION=%s\n' "$(readlink -f /run/current-system)" "$(cat /etc/kirios/generation)"
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--system", choices=["x86_64-linux", "aarch64-linux"], default="x86_64-linux")
    parser.add_argument("--scenario", choices=["success", "failed-install", "power-cut"], default="success")
    for key in ("iso", "qemu", "firmware", "variables", "mkfs", "output"):
        parser.add_argument("--" + key, required=True, type=Path)
    args = parser.parse_args()
    host = os.uname()
    if host.sysname != "Linux" or host.machine + "-linux" != args.system:
        raise ValueError("Install check requires a native matching Linux/KVM runner")
    arm = args.system == "aarch64-linux"
    efi_binary = "BOOTAA64.EFI" if arm else "BOOTX64.EFI"
    serial_device = "ttyAMA0" if arm else "ttyS0"
    def guest_script(text):
        return (text.replace("@PLAN_FIXTURE@", "valid-arm.json" if arm else "valid-x86.json")
                .replace("@EFI_BINARY@", efi_binary).replace("@SERIAL@", serial_device)
                .replace("@TARGET_HASH@", "dd if=/dev/sda iflag=direct bs=16M status=none | sha256sum"
                         if arm else "sha256sum /dev/sda"))
    args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    evidence = {"system": args.system, "nativeRunner": True, "passed": False, "scenario": args.scenario, "iso": str(args.iso), "isoSha256": digest(args.iso),
                "firmwareSha256": digest(args.firmware), "variablesSeedSha256": digest(args.variables),
                "credentialsExported": False, "secureBootSupported": False, "boots": {}}
    password = "Kiri-" + secrets.token_hex(18)
    with tempfile.TemporaryDirectory(prefix="kin-", dir=os.environ.get("TMPDIR")) as tmp:
        folder = Path(tmp).resolve()
        # Bind via relative socket names; Linux sockaddr_un has a small path bound.
        os.chdir(folder)
        shutil.copyfile(args.variables, folder / "vars.fd")
        for name, size in [("target.raw", 16 << 30), ("sentinel.raw", 128 << 20)]:
            with (folder / name).open("wb") as stream:
                stream.truncate(size)
        subprocess.run([str(args.mkfs), "-F", "-q", str(folder / "sentinel.raw")], check=True)
        sentinel_before = digest(folder / "sentinel.raw")
        evidence["sentinelSha256Before"] = sentinel_before
        console = None

        def boot(stage, live=False, online=True):
            nonlocal console
            print(json.dumps({"stage": stage, "isoAttached": live, "networkAttached": online}), flush=True)
            (folder / "serial").unlink(missing_ok=True)
            (folder / "qmp").unlink(missing_ok=True)
            command = [str(args.qemu), "-machine", ("virt,accel=kvm,gic-version=host,memory-backend=kirios.ram,dump-guest-core=off" if arm else "q35,accel=kvm,dump-guest-core=off"), "-cpu", "host", "-m", "4096", "-smp", ("4" if arm else "2"),
                       "-qmp", "unix:qmp,server=on,wait=off", "-display", "none", "-monitor", "none", "-serial", "unix:serial,server=on,wait=off", "-no-reboot",
                       "-drive", f"if=pflash,format=raw,unit=0,readonly=on,file={args.firmware}",
                       "-drive", "if=pflash,format=raw,unit=1,file=vars.fd", "-device", "virtio-scsi-pci,id=scsi0"]
            if arm:
                # The nested runner's lazy allocation timed out on repeated
                # verification. Preallocate the same private 4 GiB; all product
                # stages, full target hashes and deadlines remain unchanged.
                command += ["-object", "memory-backend-ram,id=kirios.ram,size=4096M,prealloc=on"]
            for i, serial in enumerate(["KIRIOS_TARGET_01", "KIRIOS_SENTINEL"]):
                name = "target.raw" if i == 0 else "sentinel.raw"
                command += ["-drive", f"if=none,id=disk{i},format=raw,file={name}"]
                if i == 0:
                    command += ["-device", f"scsi-hd,bus=scsi0.0,drive=disk{i},scsi-id=0,serial={serial}"]
            if live:
                # Use the same read-only optical transport on both runners.
                # QEMU 10.2.4 ahci_pio_transfer crashed with legacy -cdrom.
                command += ["-device", "virtio-scsi-pci,id=cdscsi",
                            "-drive", f"if=none,id=iso,format=raw,media=cdrom,readonly=on,file={args.iso}",
                            "-device", "scsi-cd,bus=cdscsi.0,drive=iso,bootindex=1"]
            elif not arm:
                command += ["-boot", "order=c"]
            if online:
                command += ["-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0"]
            else:
                command += ["-nic", "none"]
            evidence["boots"][stage] = {"qemuArgv": command, "isoAttached": live, "networkAttached": online}
            # Console connects using the short current-working-directory socket.
            console = Console(command, Path("."), args.output / (stage + ".serial.log"), password)
            console.guest_script = guest_script
            if live:
                console.login_live()
            else:
                console.login_installed(password)
            console.command('udevadm settle; test "$(lsblk -dn -o SERIAL /dev/sda | xargs)" = KIRIOS_TARGET_01')
            evidence["boots"][stage]["sentinelQmpCommand"] = attach_sentinel()
            if arm:
                # A block node can appear before udev exposes its serial. Wait
                # for the required identity, not only the node's existence.
                console.command('for _ in $(seq 1 300); do if test "$(lsblk -dn -o SERIAL /dev/sdb 2>/dev/null | xargs)" = KIRIOS_SENTINEL; then break; fi; sleep 0.1; done; udevadm settle; lsblk -dn -o NAME,TYPE,SERIAL; test "$(lsblk -dn -o SERIAL /dev/sdb | xargs)" = KIRIOS_SENTINEL')
            else:
                console.command('for _ in $(seq 1 100); do test -b /dev/sdb && break; sleep 0.1; done; udevadm settle; test "$(lsblk -dn -o SERIAL /dev/sdb | xargs)" = KIRIOS_SENTINEL')
            return console

        def install_case(action):
            print(json.dumps({"installationCase": action}), flush=True)
            started = time.monotonic()
            console.clear()
            console.send("kirios-setup --install-vm-plan /tmp/kirios-install-plan.json; rc=$?; printf '\\nKIRIOS_INSTALL_EXIT=%s\\n' \"$rc\"")
            # Preparation has a product-enforced 600-second bound before consent.
            # Permit that full stage, but report a refusal immediately.
            ready = console.wait(re.compile(rb"New kirios password|KIRIOS_INSTALL_EXIT=(\d+)\r?\n"), 630)
            if ready.group(1) is not None:
                code = ready.group(1).decode()
                console.wait(re.compile(rb"\[.*@.*[\]$#] "), 15)
                data = console.command("tail -n 32 /run/kirios-installer/install.log; jq -rs 'map(.stage)' /run/kirios-installer/install-journal.jsonl; free -m; ps -C nix-store -o comm,stat,wchan:24 --no-headers || true", timeout=30)
                # No credentials have been requested; still apply the console's
                # secret filter before retaining bounded root diagnostics.
                diagnostic = data.replace(console.secret, b"[REDACTED-CREDENTIAL]")
                (args.output / "preparation-failure.log").write_bytes(diagnostic)
                evidence["preparationFailure"] = {"exit": int(code), "diagnostic": "preparation-failure.log"}
                print(json.dumps({"installationCase": action, "preparationExit": int(code),
                                  "hostSeconds": round(time.monotonic() - started, 3)}), flush=True)
                raise RuntimeError("Preparation refused with exit " + ready.group(1).decode())
            console.send(password)
            console.wait(b"Repeat password (hidden):", 30)
            console.send(password if action != "mismatch" else password + "different")
            if action != "mismatch":
                console.wait(b"VM install confirmation", 30)
                phrase = re.findall(rb"Type exactly: (INSTALL-VM [^\r\n]+)", console.received)[-1].decode()
                console.send(phrase if action == "correct" else "wrong")
            # ARM must allow both existing product stages: format (180s),
            # install (600s), plus 30s for handoff. Product limits stay fixed.
            execution_timeout = 810 if arm and action == "correct" else 600
            if action == "correct" and args.scenario == "power-cut":
                outcome = console.wait(re.compile(rb"\r\nKIRIOS_POWER_CUT_READY\r\n|KIRIOS_INSTALL_EXIT=(\d+)"), execution_timeout)
                if outcome.group(1) is not None:
                    # Collect fixed-scope diagnostics if the install terminated
                    # before the observer cut power; do not wait ten minutes.
                    console.wait(re.compile(rb"\[.*@.*[\]$#] "), 15)
                    console.command("cat /run/kirios-installer/install.log; systemctl status kirios-test-power-cut.service --no-pager || true; journalctl -u kirios-test-power-cut.service --no-pager -n 20")
                    raise RuntimeError("Installer exited before the planned power cut")
                console.process.kill()
                console.process.wait(timeout=15)
                console.close()
                return -9
            match = console.wait(re.compile(rb"\r?\nKIRIOS_INSTALL_EXIT=(\d+)\r?\n"), execution_timeout)
            console.wait(re.compile(rb"\[.*@.*[\]$#] "), 15)
            print(json.dumps({"installationCase": action, "exit": int(match.group(1)),
                              "hostSeconds": round(time.monotonic() - started, 3)}), flush=True)
            return int(match.group(1))

        try:
            initial = boot("install", live=True, online=False).command(PREPARE)
            exported = re.search(rb"KIRIOS_SOURCE_JSON=([^\r\n]+)", initial)
            evidence["sourceMetadata"] = json.loads(base64.b64decode(exported.group(1)))
            if args.scenario == "success":
                # A valid desktop plan must never select a different prebuilt
                # system from these accepted console installation images.
                if not arm:
                    console.command("jq '.target.hostProfile = \"vm-desktop\" | .features.desktop = true' /tmp/kirios-install-plan.json > /tmp/kirios-desktop-plan.json")
                    console.command("kirios-setup --install-vm-plan /tmp/kirios-desktop-plan.json </dev/tty && exit 1 || test $? = 3", root=False)
                    console.command(r'''test ! -e /run/kirios-installer/format-attempted.json; test "$(@TARGET_HASH@ | cut -d' ' -f1)" = "$(cat /run/kirios-installer/target-before.sha256)"''')
                    evidence["desktopProfileRefusedBeforeWrites"] = True
                console.command(r'''
printf '%s\n' '{}' > /run/kirios-installer/install-journal.jsonl
chmod 0600 /run/kirios-installer/install-journal.jsonl
''')
                console.command("kirios-setup --install-vm-plan /tmp/kirios-install-plan.json </dev/tty && exit 1 || test $? = 13", root=False)
                console.command("rm /run/kirios-installer/install-journal.jsonl")
                evidence["invalidJournalExit"] = 13
                console.command(r'''
object=$(readlink -f /nix/store/*-nixos-system-kirios-vm-kirios-installed/etc/kirios/generation)
printf '%s\n' corrupt-development-fixture > /run/kirios-installer/corrupt-object
mount --bind /run/kirios-installer/corrupt-object "$object"
printf '%s\n' "$object" > /run/kirios-installer/corrupt-object-path
''')
                console.command("kirios-setup --install-vm-plan /tmp/kirios-install-plan.json </dev/tty && exit 1 || test $? = 12", root=False, timeout=630)
                console.command(r'''
umount "$(cat /run/kirios-installer/corrupt-object-path)"
rm /run/kirios-installer/corrupt-object /run/kirios-installer/corrupt-object-path
test ! -e /run/kirios-installer/format-attempted.json
test "$(@TARGET_HASH@ | cut -d' ' -f1)" = "$(cat /run/kirios-installer/target-before.sha256)"
''')
                evidence["corruptClosureExit"] = 12
                evidence["corruptClosureNoWrites"] = True
            for action in ("mismatch", "wrong"):
                evidence[action + "Exit"] = install_case(action)
                assert evidence[action + "Exit"] == 7
            console.command(r'''test ! -e /run/kirios-installer/format-attempted.json; test "$(@TARGET_HASH@ | cut -d' ' -f1)" = "$(cat /run/kirios-installer/target-before.sha256)"''')
            evidence["negativeCasesNoWrites"] = True
            if args.scenario == "failed-install":
                # Rescue-root fixture: fail the real stage after Disko, without
                # adding a product fault switch or caller-controlled command.
                console.command("mkdir /mnt/kirios-target")
            if args.scenario == "power-cut":
                # Observe a synced target checkpoint, then remove VM power
                # during the first closure installation.
                console.command(r'''
systemd-run --unit=kirios-test-power-cut --collect /run/current-system/sw/bin/bash -c '
export PATH=/run/current-system/sw/bin
while ! grep -Fq "KiriOS durable checkpoint: recovery-install-started" /run/kirios-installer/install.log 2>/dev/null; do sleep 0.02; done
printf "\nKIRIOS_POWER_CUT_READY\n" > /dev/@SERIAL@'

''')
            evidence["installExit"] = install_case("correct")
            if args.scenario != "success":
                if args.scenario == "failed-install":
                    assert evidence["installExit"] == 12
                    data = console.command(r'''
test -f /run/kirios-installer/format-attempted.json
test "$(stat -c '%U:%a:%h' /run/kirios-installer/install-journal.jsonl)" = root:600:1
jq -es '.[-1].stage == "failed" and .[-1].errorExit == 12' /run/kirios-installer/install-journal.jsonl
printf 'KIRIOS_JOURNAL_JSON='
base64 -w0 /run/kirios-installer/install-journal.jsonl
printf '\n'
''')
                    evidence["failedJournal"] = decode_journal(data)
                    console.command(r'''
sudo -n @TARGET_HASH@ | cut -d' ' -f1 > /tmp/partial-before.sha256
kirios-setup --install-vm-plan /tmp/kirios-install-plan.json </dev/tty && exit 1 || test $? = 11
test "$(sudo -n @TARGET_HASH@ | cut -d' ' -f1)" = "$(cat /tmp/partial-before.sha256)"
''', root=False)
                    evidence["sameBootRetryExit"] = 11
                    console.poweroff()
                else:
                    assert evidence["installExit"] == -9
                console = None
                c = boot("partial-inspect", live=True, online=False)
                c.command(PREPARE)
                if args.scenario == "power-cut":
                    data = c.command(r'''
root=/mnt/kirios-journal-audit
mkdir "$root"
mount -t btrfs -o ro,rescue=nologreplay,subvol=@root /dev/sda2 "$root"
test "$(stat -c '%U:%a:%h' "$root/var/lib/kirios/install-journal.jsonl")" = root:600:1
journal="$root/var/lib/kirios/install-journal.jsonl"
jq -es 'any(.[]; .stage == "recovery-install-started") and all(.[]; .stage != "installation-verified" and .stage != "completed")' "$journal"
test "$(jq -rs '[.[] | select(.binding)] | last | .binding.sourceNarHash' "$journal")" = "$(jq -r .sourceNarHash /etc/kirios/installer-source.json)"
test "$(jq -rs '[.[] | select(.filesystems)] | last | .filesystems.rootUuid' "$journal")" = "$(blkid -s UUID -o value /dev/sda2)"
test "$(jq -rs '[.[] | select(.filesystems)] | last | .filesystems.espUuid' "$journal")" = "$(blkid -s UUID -o value /dev/sda1)"
printf 'KIRIOS_JOURNAL_JSON='
base64 -w0 "$journal"
printf '\n'
umount "$root"
rmdir "$root"
''')
                    evidence["durableJournal"] = decode_journal(data)
                # Normal installation must refuse partial layout after reboot,
                # when its per-boot RAM attempt marker is gone.
                c.command(r'''
sudo -n @TARGET_HASH@ | cut -d' ' -f1 > /tmp/partial-before.sha256
kirios-setup --install-vm-plan /tmp/kirios-install-plan.json </dev/tty && exit 1 || test $? = 5
test "$(sudo -n @TARGET_HASH@ | cut -d' ' -f1)" = "$(cat /tmp/partial-before.sha256)"
sudo -n test ! -e /run/kirios-installer/format-attempted.json
''', root=False, timeout=300)
                evidence["postRebootRetryExit"] = 5
                evidence["partialRetryNoWrites"] = True
                c.poweroff()
                console = None
                evidence["sentinelSha256After"] = digest(folder / "sentinel.raw")
                assert evidence["sentinelSha256After"] == sentinel_before
                evidence["credentialEchoDetected"] = False
                evidence["passed"] = True
                return
            if evidence["installExit"] != 0:
                console.command("cat /run/kirios-installer/install.log; cat /run/kirios-installer/format.log")
                raise RuntimeError("Installation failed")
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
            data = console.command(r'''
test "$(stat -c '%U:%a:%h' /run/kirios-installer/install-journal.jsonl)" = root:600:1
jq -es '.[-1].stage == "completed"' /run/kirios-installer/install-journal.jsonl
printf 'KIRIOS_JOURNAL_JSON='
base64 -w0 /run/kirios-installer/install-journal.jsonl
printf '\n'
''')
            evidence["completedJournal"] = decode_journal(data)
            console.command("cat /run/kirios-installer/installation.json | base64 -w0 | sed 's/^/KIRIOS_INSTALL_JSON=/'; printf '\\n'; cat /run/kirios-installer/limine.conf")
            console.poweroff()
            console = None
            evidence["sentinelSha256AfterInstall"] = digest(folder / "sentinel.raw")
            assert evidence["sentinelSha256AfterInstall"] == sentinel_before
            for stage, generation, online in [("current", "installed", True), ("offline", "installed", False), ("previous", "initial-recovery", False)]:
                c = boot(stage, online=online)
                data = c.command(VERIFY + f'\ntest "$(cat /etc/kirios/generation)" = {generation}\n')
                exported = re.search(rb"KIRIOS_BOOT_JSON=([^\r\n]+)", data)
                evidence["boots"][stage]["guest"] = {
                    "installation": json.loads(base64.b64decode(exported.group(1))),
                    "bootedSystem": re.search(rb"KIRIOS_SYSTEM=([^\r\n]+)", data).group(1).decode(),
                    "generation": re.search(rb"KIRIOS_GENERATION=([^\r\n]+)", data).group(1).decode(),
                }
                guest = evidence["boots"][stage]["guest"]
                expected = guest["installation"]["recoverySystem" if stage == "previous" else "currentSystem"]
                assert guest["bootedSystem"] == expected
                if online:
                    c.command("nm-online --quiet --timeout=60; ip -4 route show default | grep default; ping -c 2 -W 5 10.0.2.2")
                    evidence["networkPassed"] = True
                    journal = c.command("printf 'KIRIOS_JOURNAL_JSON='; base64 -w0 /var/lib/kirios/install-journal.jsonl; printf '\\n'")
                    records = decode_journal(journal)
                    assert records[-1]["stage"] == "installation-verified"
                    assert records[-1]["filesystems"] == {"espUuid": guest["installation"]["espUuid"], "rootUuid": guest["installation"]["rootUuid"]}
                    binding = [r["binding"] for r in records if "binding" in r][-1]
                    assert binding["sourceNarHash"] == evidence["sourceMetadata"]["sourceNarHash"]
                    assert binding["lockSha256"] == evidence["sourceMetadata"]["lockSha256"]
                    evidence["installedJournal"] = records
                    # Compare the actual runtime password hash against store contents;
                    # only a boolean/result is exported, never the hash itself.
                    c.command(r'''install -m 0700 -d /run/kirios-secret-check; cut -d: -f2 /etc/shadow | grep '^\$6\$' > /run/kirios-secret-check/pattern; test -s /run/kirios-secret-check/pattern; chmod 0600 /run/kirios-secret-check/pattern; if grep -rFl --binary-files=text -f /run/kirios-secret-check/pattern /nix/store >/run/kirios-secret-check/leaks; then exit 1; else test $? = 1; fi; rm /run/kirios-secret-check/pattern''', timeout=240)
                    evidence["passwordHashAbsentFromTargetStore"] = True
                if stage == "offline":
                    c.command("grep -q '^//Generation 1' /boot/limine/limine.conf; sed -i 's/^default_entry: 2$/default_entry: 3/' /boot/limine/limine.conf; grep -q '^default_entry: 3$' /boot/limine/limine.conf; sync")
                if stage == "previous":
                    # Deliberately remove only the disposable guest's fallback EFI file.
                    c.command("rm /boot/EFI/BOOT/@EFI_BINARY@; sync")
                c.poweroff()
                console = None
            c = boot("repair", live=True, online=False)
            c.command(r'''
root=/mnt/kirios-repair
test "$(lsblk -dn -o SERIAL /dev/sda | xargs)" = KIRIOS_TARGET_01
test "$(blockdev --getsize64 /dev/sda)" = 17179869184
mkdir "$root"
mount -t btrfs -o subvol=@root /dev/sda2 "$root"
mkdir -p "$root/boot" "$root/nix" "$root/home"
mount -t btrfs -o subvol=@nix /dev/sda2 "$root/nix"
mount -t btrfs -o subvol=@home /dev/sda2 "$root/home"
mount -t vfat -o umask=0077 /dev/sda1 "$root/boot"
test ! -e "$root/boot/EFI/BOOT/@EFI_BINARY@"
NIXOS_INSTALL_BOOTLOADER=1 nixos-enter --root "$root" --command '/nix/var/nix/profiles/system/bin/switch-to-configuration boot'
test -s "$root/boot/EFI/BOOT/@EFI_BINARY@"
sync
umount "$root/boot" "$root/home" "$root/nix" "$root"
rmdir "$root"
''', timeout=240)
            c.poweroff()
            console = None
            c = boot("repaired", online=False)
            c.command(VERIFY + '\ntest "$(cat /etc/kirios/generation)" = installed\n')
            c.poweroff()
            console = None
            evidence["rescueRepairPassed"] = True
            evidence["sentinelSha256After"] = digest(folder / "sentinel.raw")
            assert evidence["sentinelSha256After"] == sentinel_before
            evidence["credentialEchoDetected"] = False
            evidence["passed"] = True
        finally:
            try:
                if console is not None:
                    console.close()
            finally:
                if console is not None and console.credential_echo_detected:
                    evidence["credentialEchoDetected"] = True
                (args.output / "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n")
    print(json.dumps({"passed": evidence["passed"], "evidence": str(args.output / "evidence.json")}))


if __name__ == "__main__":
    main()
