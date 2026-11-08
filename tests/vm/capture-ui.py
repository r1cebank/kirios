#!/usr/bin/env python3
"""Capture the real ISO VGA console with pinned QEMU/OVMF on Linux/KVM.

Run through scripts/dev/remote.py. Supply an already-built ISO's immutable store
path. No disks, shared directories, SSH service or guest test backdoor are used.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import selectors
import shutil
import socket
import subprocess
import tempfile
import time


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--iso", required=True, type=Path)
    args = parser.parse_args()
    if os.uname().sysname != "Linux" or os.uname().machine != "x86_64":
        parser.error("Requires x86_64 Linux/KVM.")
    iso = args.iso.resolve(strict=True)
    iso.relative_to("/nix/store")
    root = Path(__file__).resolve().parents[2]
    os.chdir(root)
    expression = r'''
      let f = builtins.getFlake (toString ./.);
          p = f.inputs.nixpkgs.legacyPackages.x86_64-linux;
      in { qemu = p.qemu_test.outPath;
           firmware = p.OVMF.firmware; variables = p.OVMF.variables; }
    '''
    tools = json.loads(subprocess.check_output([
        "nix", "--extra-experimental-features", "nix-command flakes", "eval",
        "--no-write-lock-file", "--json", "--impure", "--expr", expression,
    ], text=True))
    output = root / "artifacts/ui-capture"
    output.mkdir(parents=True, exist_ok=False)
    evidence = {"iso": str(iso), "isoSha256": sha256(iso),
                "targetDisksAttached": 0, "screenshots": {}, "passed": False}
    with tempfile.TemporaryDirectory(prefix="kirios-ui-") as temporary:
        temp = Path(temporary)
        variables = temp / "vars.fd"
        shutil.copyfile(tools["variables"], variables)
        variables.chmod(0o600)
        command = [tools["qemu"] + "/bin/qemu-system-x86_64",
                   "-machine", "q35,accel=kvm", "-cpu", "host", "-m", "2048",
                   "-smp", "2", "-display", "none", "-vga", "std",
                   "-qmp", "unix:qmp,server=on,wait=off",
                   "-serial", "unix:serial,server=on,wait=off", "-no-reboot",
                   "-drive", f"if=pflash,format=raw,unit=0,readonly=on,file={tools['firmware']}",
                   "-drive", f"if=pflash,format=raw,unit=1,file={variables}",
                   "-cdrom", str(iso), "-boot", "order=d", "-netdev", "user,id=net0",
                   "-device", "virtio-net-pci,netdev=net0"]
        evidence["qemuVersion"] = subprocess.check_output(
            [command[0], "--version"], text=True).splitlines()[0]
        evidence["firmwareSha256"] = sha256(Path(tools["firmware"]))
        serial = socket.socket(socket.AF_UNIX)
        qmp = socket.socket(socket.AF_UNIX)
        selector = selectors.DefaultSelector()
        received = bytearray()
        process = None
        with (output / "serial.log").open("wb") as log, (output / "qemu.log").open("wb") as qlog:
            try:
                # Remote job TMPDIR paths can exceed Unix socket path limits.
                os.chdir(temp)
                process = subprocess.Popen(command, cwd=temp, stdout=qlog, stderr=subprocess.STDOUT)
                for connection, name in ((serial, "serial"), (qmp, "qmp")):
                    deadline = time.monotonic() + 20
                    while True:
                        try:
                            connection.connect(name)
                            break
                        except (FileNotFoundError, ConnectionRefusedError):
                            if process.poll() is not None or time.monotonic() > deadline:
                                raise RuntimeError(f"QEMU {name} socket unavailable")
                            time.sleep(0.1)
                qmp.settimeout(15)
                protocol = qmp.makefile("rb")
                json.loads(protocol.readline())  # QMP greeting

                def execute(name, arguments=None):
                    qmp.sendall((json.dumps({"execute": name, "arguments": arguments or {}}) + "\n").encode())
                    while True:
                        response = json.loads(protocol.readline())
                        if "error" in response:
                            raise RuntimeError(response["error"])
                        if "return" in response:
                            return response["return"]

                execute("qmp_capabilities")
                selector.register(serial, selectors.EVENT_READ)

                def wait_for(marker, timeout=60):
                    deadline = time.monotonic() + timeout
                    while marker not in received:
                        if process.poll() is not None or time.monotonic() > deadline:
                            raise RuntimeError(f"Console did not reach {marker!r}")
                        for key, _ in selector.select(timeout=1):
                            chunk = key.fileobj.recv(65536)
                            if not chunk:
                                raise RuntimeError("Serial console disconnected")
                            received.extend(chunk)
                            log.write(chunk)
                            log.flush()

                def screenshot(name):
                    # The pinned qemu_test omits libpng; retain its native PPM.
                    path = output / (name + ".ppm")
                    execute("screendump", {"filename": str(path), "format": "ppm"})
                    if path.read_bytes()[:3] != b"P6\n":
                        raise RuntimeError("QEMU did not capture a PPM")
                    evidence["screenshots"][path.name] = sha256(path)

                def key(code):
                    execute("send-key", {"keys": [{"type": "qcode", "data": code}]})

                wait_for(b"(automatic login)", 240)
                serial.sendall(b"stty -echo; sudo -n chvt 1; printf '\\nKIRIOS_UI_READY\\n'\n")
                wait_for(b"\r\nKIRIOS_UI_READY\r\n")
                time.sleep(3)
                screenshot("01-kiri-setup")
                key("2")
                time.sleep(0.2)
                key("ret")
                serial.sendall(b"for i in $(seq 1 30); do pgrep -x nmtui >/dev/null && break; sleep 1; done; pgrep -x nmtui >/dev/null && printf '\\nKIRIOS_NMTUI_READY\\n'\n")
                wait_for(b"\r\nKIRIOS_NMTUI_READY\r\n")
                time.sleep(2)
                screenshot("02-network-connections")
                # ACPI avoids racing a serial readline prompt after the marker.
                # Drain shutdown output so a full socket cannot block QEMU.
                execute("system_powerdown")
                deadline = time.monotonic() + 90
                while process.poll() is None:
                    if time.monotonic() > deadline:
                        raise RuntimeError("Guest did not power off within 90 seconds")
                    for item, _ in selector.select(timeout=1):
                        chunk = item.fileobj.recv(65536)
                        if chunk:
                            log.write(chunk)
                            log.flush()
                        else:
                            selector.unregister(serial)
                if process.returncode != 0:
                    raise RuntimeError(f"QEMU poweroff exit {process.returncode}")
                evidence.update(cleanPoweroff=True, passed=True)
            finally:
                if process is not None and process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait()
                serial.close()
                qmp.close()
                selector.close()
                (output / "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n")


if __name__ == "__main__":
    main()
