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


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1048576), b""):
            h.update(chunk)
    return h.hexdigest()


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
        self.send("kirios")
        self.wait(b"Password:", 30)
        self.send(password)
        self.wait(re.compile(rb"\[kirios@kirios-vm.*\$ "), 60)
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
test -d /sys/firmware/efi
test "$(findmnt -n -o FSTYPE /)" = tmpfs
test "$(lsblk -dn -o SERIAL /dev/sda | xargs)" = KIRIOS_TARGET_01
test "$(blockdev --getsize64 /dev/sda)" = 17179869184
test "$(lsblk -dn -o SERIAL /dev/sdb | xargs)" = KIRIOS_SENTINEL
jq --slurpfile m /etc/kirios/installer-source.json '.release.sourceNarHash=$m[0].sourceNarHash | .release.flakeLockSha256=$m[0].lockSha256' /etc/kirios/install-source/tests/fixtures/install-plan/valid-x86.json > /tmp/kirios-install-plan.json
chmod 0644 /tmp/kirios-install-plan.json
sha256sum /dev/sda | cut -d' ' -f1 > /run/kirios-installer/target-before.sha256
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
test -s /boot/EFI/BOOT/BOOTX64.EFI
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
printf 'KIRIOS_BOOT_JSON='
base64 -w0 /var/lib/kirios/installation.json
printf '\nKIRIOS_SYSTEM=%s\nKIRIOS_GENERATION=%s\n' "$(readlink -f /run/current-system)" "$(cat /etc/kirios/generation)"
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("iso", "qemu", "firmware", "variables", "mkfs", "output"):
        parser.add_argument("--" + key, required=True, type=Path)
    args = parser.parse_args()
    args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    evidence = {"passed": False, "iso": str(args.iso), "isoSha256": digest(args.iso),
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
            command = [str(args.qemu), "-machine", "q35,accel=kvm", "-cpu", "host", "-m", "4096", "-smp", "2",
                       "-display", "none", "-monitor", "none", "-serial", "unix:serial,server=on,wait=off", "-no-reboot",
                       "-drive", f"if=pflash,format=raw,unit=0,readonly=on,file={args.firmware}",
                       "-drive", "if=pflash,format=raw,unit=1,file=vars.fd", "-device", "virtio-scsi-pci,id=scsi0"]
            for i, serial in enumerate(["KIRIOS_TARGET_01", "KIRIOS_SENTINEL"]):
                name = "target.raw" if i == 0 else "sentinel.raw"
                command += ["-drive", f"if=none,id=disk{i},format=raw,file={name}",
                            "-device", f"scsi-hd,bus=scsi0.0,drive=disk{i},serial={serial}"]
            if live:
                command += ["-cdrom", str(args.iso), "-boot", "order=d"]
            else:
                command += ["-boot", "order=c"]
            if online:
                command += ["-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0"]
            else:
                command += ["-nic", "none"]
            evidence["boots"][stage] = {"qemuArgv": command, "isoAttached": live, "networkAttached": online}
            # Console connects using the short current-working-directory socket.
            console = Console(command, Path("."), args.output / (stage + ".serial.log"), password)
            if live:
                console.login_live()
            else:
                console.login_installed(password)
            return console

        def install_case(action):
            print(json.dumps({"installationCase": action}), flush=True)
            console.clear()
            console.send("kirios-setup --install-vm-plan /tmp/kirios-install-plan.json; rc=$?; printf '\\nKIRIOS_INSTALL_EXIT=%s\\n' \"$rc\"")
            console.wait(b"New kirios password", 240)
            console.send(password)
            console.wait(b"Repeat password (hidden):", 30)
            console.send(password if action != "mismatch" else password + "different")
            if action != "mismatch":
                console.wait(b"VM install confirmation", 30)
                phrase = re.findall(rb"Type exactly: (INSTALL-VM [^\r\n]+)", console.received)[-1].decode()
                console.send(phrase if action == "correct" else "wrong")
            match = console.wait(re.compile(rb"\r?\nKIRIOS_INSTALL_EXIT=(\d+)\r?\n"), 600)
            console.wait(re.compile(rb"\[.*@.*[\]$#] "), 15)
            return int(match.group(1))

        try:
            initial = boot("install", live=True, online=False).command(PREPARE)
            exported = re.search(rb"KIRIOS_SOURCE_JSON=([^\r\n]+)", initial)
            evidence["sourceMetadata"] = json.loads(base64.b64decode(exported.group(1)))
            for action in ("mismatch", "wrong"):
                evidence[action + "Exit"] = install_case(action)
                assert evidence[action + "Exit"] == 7
            console.command(r'''test ! -e /run/kirios-installer/format-attempted.json; test "$(sha256sum /dev/sda | cut -d' ' -f1)" = "$(cat /run/kirios-installer/target-before.sha256)"''')
            evidence["negativeCasesNoWrites"] = True
            evidence["installExit"] = install_case("correct")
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
if grep -Fq -f /run/kirios-installer/hash-pattern /run/kirios-installer/install.log /run/kirios-installer/format.log; then exit 1; else test $? = 1; fi
rm /run/kirios-installer/hash-pattern
umount "$root"
rmdir "$root"
''')
            evidence["passwordHashAbsentFromInstallerLogs"] = True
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
                    # Compare the actual runtime password hash against store contents;
                    # only a boolean/result is exported, never the hash itself.
                    c.command(r'''install -m 0700 -d /run/kirios-secret-check; cut -d: -f2 /etc/shadow | grep '^\$6\$' > /run/kirios-secret-check/pattern; test -s /run/kirios-secret-check/pattern; chmod 0600 /run/kirios-secret-check/pattern; if grep -rFl --binary-files=text -f /run/kirios-secret-check/pattern /nix/store >/run/kirios-secret-check/leaks; then exit 1; else test $? = 1; fi; rm /run/kirios-secret-check/pattern''', timeout=240)
                    evidence["passwordHashAbsentFromTargetStore"] = True
                if stage == "offline":
                    c.command("grep -q '^//Generation 1' /boot/limine/limine.conf; sed -i 's/^default_entry: 2$/default_entry: 3/' /boot/limine/limine.conf; grep -q '^default_entry: 3$' /boot/limine/limine.conf; sync")
                if stage == "previous":
                    # Deliberately remove only the disposable guest's fallback EFI file.
                    c.command("rm /boot/EFI/BOOT/BOOTX64.EFI; sync")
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
test ! -e "$root/boot/EFI/BOOT/BOOTX64.EFI"
NIXOS_INSTALL_BOOTLOADER=1 nixos-enter --root "$root" --command '/nix/var/nix/profiles/system/bin/switch-to-configuration boot'
test -s "$root/boot/EFI/BOOT/BOOTX64.EFI"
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
