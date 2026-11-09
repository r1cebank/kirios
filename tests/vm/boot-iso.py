"""Boot the unmodified development ISO through UEFI and its local console.

Native matching Linux/KVM only; fixed disposable disk fixtures.
Preflight attaches disposable target/sentinel image files; rescue attaches no
target. No host device, shared directory, SSH or test backdoor.
Firmware variables and console scratch data are disposable; evidence is retained.
"""

import argparse
import base64
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import selectors
import shutil
import socket
import subprocess
import tempfile
import time

from qmp import attach_sentinel


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


GUEST_CHECK = r"""
set -euo pipefail
test -d /sys/firmware/efi
test "$(uname -m)" = @ARCH@
test "$(findmnt -n -o FSTYPE /)" = tmpfs
test "$(findmnt -n -o FSTYPE /iso)" = iso9660
findmnt -n -o OPTIONS /iso | grep -qw ro
test "$(lsblk -dn -o TYPE | grep -c '^disk$' || true)" = 0
systemctl is-active NetworkManager.service
nm-online --quiet --timeout=60
systemctl is-active firewall.service
! systemctl is-active --quiet sshd.service
nmcli -t -f STATE general | grep -qx connected
ip route show default | grep -q default
ping -c 1 -W 5 10.0.2.2
for tool in nix nixos-install nixos-generate-config nmcli nmtui timedatectl dig curl openssl jq lsblk lspci lsusb; do
  command -v "$tool"
done
nmtui --help >/dev/null
test "$(timedatectl show -p CanNTP --value)" = yes
systemctl is-active systemd-timesyncd.service
sb=unavailable
for var in /sys/firmware/efi/efivars/SecureBoot-*; do
  test -f "$var" || continue
  sb=$(od -An -t u1 -j4 -N1 "$var" | tr -d ' \n')
  test "$sb" = 0
done
test "$(jq -r .secureBootSupported /etc/kirios/installer-source.json)" = false
test "$(jq -r .installerStage /etc/kirios/installer-source.json)" = @STAGE@
test -r /etc/kirios/installer-help.txt
kirictl hardware probe --json > /tmp/kirios-probe.json
jq -e '.ok and .data.system == "@SYSTEM@"' /tmp/kirios-probe.json
kirios-setup --help > /tmp/kirios-setup-help.txt
grep -q -- '--install-vm-plan' /tmp/kirios-setup-help.txt
grep -q -- '--format-vm-plan' /tmp/kirios-setup-help.txt
jq -n --slurpfile metadata /etc/kirios/installer-source.json \
  --arg kernel "$(uname -r)" --arg clock "$(timedatectl status)" \
  --arg network "$(nmcli general status; nmcli device status; ip route)" \
  --arg disks "$(lsblk -o NAME,TYPE,SIZE,MOUNTPOINTS)" \
  --arg cmdline "$(cat /proc/cmdline)" --arg secureBoot "$sb" \
  '{metadata:$metadata[0],kernel:$kernel,clock:$clock,network:$network,disks:$disks,cmdline:$cmdline,secureBoot:$secureBoot}' \
  > /tmp/kirios-iso-guest.json
"""

GUEST_EXPORT = r"""
export_evidence() {
  rc=$?
  trap - EXIT
  set +e
  test -s /tmp/kirios-iso-guest.json || printf '{}\n' > /tmp/kirios-iso-guest.json
  for entry in hardwareProbe:probe preflight:preflight offlinePreflight:offline planPreview:plan-preview planReview:plan-review vmFormat:vm-format; do
    key=${entry%%:*}
    file=/tmp/kirios-${entry#*:}.json
    if test -s "$file" && jq -e 'type == "object"' "$file" >/dev/null; then
      jq --arg key "$key" --slurpfile value "$file" '. + {($key): $value[0]}' \
        /tmp/kirios-iso-guest.json > /tmp/kirios-iso-export.json &&
        mv /tmp/kirios-iso-export.json /tmp/kirios-iso-guest.json
    fi
  done
  printf '\nKIRIOS_GUEST_JSON='
  base64 -w0 /tmp/kirios-iso-guest.json
  printf '\n'
  exit "$rc"
}
trap export_evidence EXIT
"""


EXIT_MARKER = re.compile(rb"(?:^|\r?\n)KIRIOS_CHECK_EXIT=(\d+)\r?\n")


def platform_spec(system, scenario):
    if system not in ("x86_64-linux", "aarch64-linux"):
        raise ValueError("Unsupported ISO test architecture")
    if system == "x86_64-linux":
        return ("x86_64", "q35,accel=kvm", "BOOTX64.EFI", "M1-06-vm-journal")
    return ("aarch64", "virt,accel=kvm,gic-version=host", "BOOTAA64.EFI",
            "M1-07-arm-vm-journal")


def require_native(system):
    host = os.uname()
    if host.sysname != "Linux" or host.machine + "-linux" != system:
        raise ValueError("ISO check requires a native matching Linux/KVM runner")


def boot_command(args, variables):
    _, machine, _, _ = platform_spec(args.system, args.scenario)
    command = [str(args.qemu), "-machine", machine, "-cpu", "host",
               "-qmp", "unix:qmp,server=on,wait=off", "-m", "3072", "-smp", "2", "-display", "none", "-monitor", "none",
               "-serial", "unix:serial,server=on,wait=off", "-no-reboot",
               "-drive", f"if=pflash,format=raw,unit=0,readonly=on,file={args.firmware}",
               "-drive", f"if=pflash,format=raw,unit=1,file={variables}"]
    if args.system == "x86_64-linux":
        command += ["-cdrom", str(args.iso), "-boot", "order=d"]
    else:
        command += ["-device", "virtio-scsi-pci,id=cdscsi",
                    "-drive", f"if=none,id=iso,format=raw,media=cdrom,readonly=on,file={args.iso}",
                    "-device", "scsi-cd,bus=cdscsi.0,drive=iso,bootindex=1"]
    return command + ["-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0"]


def guest_result(received):
    """Parse completed diagnostics even when the guest check returned nonzero."""
    match = EXIT_MARKER.search(received)
    if match is None:
        raise ValueError("Guest check has no complete exit marker")
    lines = received.replace(b"\r\n", b"\n").splitlines()
    exports = [line for line in lines if line.startswith(b"KIRIOS_GUEST_JSON=")]
    if len(exports) != 1:
        raise ValueError("Expected exactly one guest diagnostic export")
    guest = json.loads(base64.b64decode(exports[0].split(b"=", 1)[1], validate=True))
    if not isinstance(guest, dict):
        raise ValueError("Guest diagnostics must be an object")
    return int(match.group(1)), guest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--system", choices=["x86_64-linux", "aarch64-linux"], default="x86_64-linux")
    for name in ("iso", "qemu", "firmware", "variables", "xorriso", "metadata", "output"):
        parser.add_argument(f"--{name}", required=True, type=Path)
    parser.add_argument("--scenario", choices=["rescue", "preflight", "plan", "format"], default="rescue")
    parser.add_argument("--mkfs", type=Path)
    parser.add_argument("--preflight-script", type=Path)
    parser.add_argument("--contracts", type=Path)
    parser.add_argument("--require-online", action="store_true",
                        help="Outside the Nix sandbox, require real DNS/HTTPS/NTP success")
    args = parser.parse_args()
    arch, _, efi_binary, stage = platform_spec(args.system, args.scenario)
    require_native(args.system)
    args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    # Use a relative socket path, including inside long remote job directories.
    with tempfile.TemporaryDirectory(prefix="ki-", dir=os.environ.get("TMPDIR")) as temporary:
        temp = Path(temporary)
        variables = temp / "vars.fd"
        shutil.copyfile(args.variables, variables)
        variables.chmod(0o600)
        for source, filename in (("/EFI/BOOT/grub.cfg", "grub.cfg"), (f"/EFI/BOOT/{efi_binary}", efi_binary)):
            subprocess.run([str(args.xorriso), "-osirrox", "on", "-indev", str(args.iso),
                            "-extract", source, str(args.output / filename)], check=True)
        with (args.output / "eltorito.txt").open("w") as report:
            subprocess.run([str(args.xorriso), "-indev", str(args.iso), "-report_el_torito", "plain"],
                           stdout=report, stderr=subprocess.STDOUT, check=True)
        command = boot_command(args, variables)
        disk_files = []
        base_check = GUEST_CHECK.replace("@ARCH@", arch).replace("@SYSTEM@", args.system).replace("@STAGE@", stage)
        guest_check = base_check
        if args.scenario in ("preflight", "plan", "format"):
            if not all([args.mkfs, args.preflight_script, args.contracts]):
                parser.error("preflight requires --mkfs, --preflight-script and --contracts")
            for filename, size in (("target.raw", 16 * 1024**3), ("sentinel.raw", 128 * 1024**2)):
                path = temp / filename
                with path.open("wb") as disk:
                    disk.truncate(size)
                disk_files.append(path)
            subprocess.run([str(args.mkfs), "-F", "-q", str(disk_files[1])], check=True)
            command += ["-device", "virtio-scsi-pci,id=scsi0"]
            for index, (path, serial_number) in enumerate(zip(disk_files, ["KIRIOS_TARGET_01", "KIRIOS_SENTINEL"])):
                command += ["-drive", f"if=none,id=disk{index},format=raw,file={path}"]
                if index == 0:
                    command += ["-device", f"scsi-hd,bus=scsi0.0,drive=disk{index},scsi-id=0,serial={serial_number}"]
            online = "export KIRIOS_REQUIRE_ONLINE=1\n" if args.require_online else ""
            guest_check = base_check.replace("= 0\nsystemctl is-active NetworkManager", "= 2\nsystemctl is-active NetworkManager") + online + args.preflight_script.read_text()
            if args.scenario in ("plan", "format"):
                guest_check += "\nbash /etc/kirios/install-source/tests/vm/plan-check.sh\n"
            if args.scenario == "format":
                guest_check += "\nbash /etc/kirios/install-source/tests/vm/format-check.sh\n"
        evidence = {"system": args.system, "nativeRunner": True,
                    "iso": str(args.iso), "isoSha256": sha256(args.iso),
                    "isoBytes": args.iso.stat().st_size, "qemuArgv": command,
                    "qemuVersion": subprocess.check_output([str(args.qemu), "--version"], text=True).splitlines()[0],
                    "firmwareSha256": sha256(args.firmware), "variablesSeedSha256": sha256(args.variables),
                    "efiBinarySha256": sha256(args.output / efi_binary),
                    "grubConfigSha256": sha256(args.output / "grub.cfg"),
                    "targetDisksAttached": len(disk_files), "scenario": args.scenario,
                    "requireOnline": args.require_online,
                    "diskHashesBefore": {p.name: sha256(p) for p in disk_files}, "passed": False}
        process = None
        connection = socket.socket(socket.AF_UNIX)
        selector = selectors.DefaultSelector()
        received = bytearray()
        started = time.monotonic()

        def wait_for(marker, timeout):
            deadline = time.monotonic() + timeout
            while not (marker.search(received) if hasattr(marker, "search") else marker in received):
                if process.poll() is not None:
                    raise RuntimeError(f"QEMU exited {process.returncode} before {marker!r}")
                if time.monotonic() > deadline:
                    raise TimeoutError(f"Console did not reach {marker!r}")
                for key, _ in selector.select(timeout=1):
                    chunk = key.fileobj.recv(65536)
                    if not chunk:
                        raise RuntimeError("Serial console disconnected")
                    received.extend(chunk)
                    serial.write(chunk)
                    serial.flush()

        with (args.output / "serial.log").open("wb") as serial, (args.output / "qemu.log").open("wb") as qemu_log:
            try:
                os.chdir(temp)
                process = subprocess.Popen(command, stdout=qemu_log, stderr=subprocess.STDOUT)
                deadline = time.monotonic() + 20
                while True:
                    try:
                        connection.connect("serial")
                        break
                    except (FileNotFoundError, ConnectionRefusedError):
                        if process.poll() is not None or time.monotonic() > deadline:
                            raise RuntimeError("QEMU serial socket did not become ready")
                        time.sleep(0.1)
                selector.register(connection, selectors.EVENT_READ)
                wait_for(b"(automatic login)", 240)
                connection.sendall(b"stty -echo; printf '\\nKIRIOS_CONSOLE_READY\\n'\n")
                wait_for(b"\r\nKIRIOS_CONSOLE_READY\r\n", 30)
                if disk_files:
                    connection.sendall(b"udevadm settle; test \"$(lsblk -dn -o SERIAL /dev/sda | xargs)\" = KIRIOS_TARGET_01 && printf '\\nKIRIOS_TARGET_READY\\n'\n")
                    wait_for(b"\r\nKIRIOS_TARGET_READY\r\n", 30)
                    evidence["sentinelQmpCommand"] = attach_sentinel()
                    guest_check = "for _ in $(seq 1 100); do test -b /dev/sdb && break; sleep 0.1; done\nudevadm settle\n" + guest_check
                payload = base64.b64encode(gzip.compress((GUEST_EXPORT + guest_check).encode(), mtime=0)).decode()
                if len(payload) > 3600:
                    raise RuntimeError("Compressed console script exceeds safe canonical-input length")
                connection.sendall((f"printf %s '{payload}' | base64 -d | gzip -d | sudo -n bash; "
                                    "rc=$?; printf '\\nKIRIOS_CHECK_EXIT=%s\\n' \"$rc\"; "
                                    "sudo -n systemctl poweroff\n").encode())
                wait_for(EXIT_MARKER, 900 if args.scenario == "format" else (300 if args.require_online else 180))
                code, evidence["guest"] = guest_result(received)
                evidence["guestCheckExit"] = code
                # Continue draining serial output while the same shell command
                # powers off. Sending another command before readline returns
                # to its prompt can lose input during terminal mode changes.
                deadline = time.monotonic() + 90
                while process.poll() is None:
                    if time.monotonic() > deadline:
                        raise TimeoutError("Guest did not power off within 90 seconds")
                    for key, _ in selector.select(timeout=1):
                        chunk = key.fileobj.recv(65536)
                        if chunk:
                            serial.write(chunk)
                            serial.flush()
                            received.extend(chunk)
                        else:
                            selector.unregister(connection)
                if process.returncode != 0:
                    raise RuntimeError(f"QEMU poweroff exit {process.returncode}")
                evidence["cleanPoweroff"] = True
                evidence["diskHashesAfter"] = {p.name: sha256(p) for p in disk_files}
                if args.scenario == "format":
                    before, after = evidence["diskHashesBefore"], evidence["diskHashesAfter"]
                    if before["sentinel.raw"] != after["sentinel.raw"]:
                        raise RuntimeError("VM formatting changed the sentinel disk")
                    if code == 0 and before["target.raw"] == after["target.raw"]:
                        raise RuntimeError("VM format scenario did not change its target disk")
                elif evidence["diskHashesBefore"] != evidence["diskHashesAfter"]:
                    raise RuntimeError("Preflight changed a disposable target/sentinel disk")
                if code != 0:
                    raise RuntimeError(f"Guest check exited {code}; diagnostics retained in evidence.json")
                if evidence["guest"]["metadata"] != json.loads(args.metadata.read_text()):
                    raise RuntimeError("Booted ISO metadata differs from the flake output")
                if args.scenario in ("preflight", "plan", "format"):
                    import jsonschema
                    from referencing import Registry, Resource
                    schemas = [json.loads((args.contracts / name).read_text()) for name in ("hardware-probe.schema.json", "preflight.schema.json", "install-plan.schema.json", "install-plan-preview.schema.json")]
                    registry = Registry().with_resources((s["$id"], Resource.from_contents(s)) for s in schemas)
                    for key, schema in (("hardwareProbe", schemas[0]), ("preflight", schemas[1]), ("offlinePreflight", schemas[1])):
                        jsonschema.Draft202012Validator(schema, registry=registry).validate(evidence["guest"][key])
                    if args.scenario in ("plan", "format"):
                        jsonschema.Draft202012Validator(schemas[3], registry=registry).validate(evidence["guest"]["planPreview"])
                        expected = {"pipedExit": 7, "wrongPhraseExit": 7, "correctPhraseExit": 0,
                                    "changedPlanExit": 7, "changedDiskExit": 5, "sourceMismatchExit": 8,
                                    "installAllowed": False}
                        if evidence["guest"]["planReview"] != expected:
                            raise RuntimeError("Plan/consent failure cases did not produce expected results")
                    if args.scenario == "format":
                        result = evidence["guest"]["vmFormat"]
                        expected = {"pipedExit": 7, "wrongPhraseExit": 7, "lockedExit": 11,
                                    "changedDiskExit": 5, "sourceMismatchExit": 8,
                                    "correctPhraseExit": 0, "retryExit": 11, "unprivilegedExit": 4}
                        if any(result[key] != value for key, value in expected.items()):
                            raise RuntimeError("VM formatting did not produce expected safety results")
                        if not result["layoutVerified"] or not result["negativeCasesNoWrites"]:
                            raise RuntimeError("VM layout or negative-case no-write verification failed")
                        if result["negativeTargetSha256Before"] != result["negativeTargetSha256After"] or result["negativeTargetSha256Before"] != evidence["diskHashesBefore"]["target.raw"]:
                            raise RuntimeError("A negative formatting case changed its target disk")
                evidence["passed"] = True
                print("PASS: actual ISO UEFI boot, local console, diagnostics, network, metadata and poweroff", flush=True)
            except Exception:
                print(received[-12000:].decode(errors="replace"), flush=True)
                qemu_log.flush()
                print((args.output / "qemu.log").read_text(errors="replace")[-4000:], flush=True)
                raise
            finally:
                if process is not None and process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait()
                connection.close()
                selector.close()
                evidence["durationSeconds"] = round(time.monotonic() - started, 2)
                (args.output / "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n")


if __name__ == "__main__":
    main()
