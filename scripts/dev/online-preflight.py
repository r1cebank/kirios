#!/usr/bin/env python3
"""Run actual ISO preflight with real DNS/HTTPS/NTP outside the Nix sandbox.

Invoke through the Documents-scoped remote job workflow. Only disposable VM
image files are attached; there is no host block-device or credential argument.
"""

import json
import os
from pathlib import Path
import subprocess


def main():
    if os.uname().sysname != "Linux" or os.uname().machine != "x86_64":
        raise SystemExit("This acceptance check requires x86_64 Linux/KVM.")
    root = Path(__file__).resolve().parents[2]
    os.chdir(root)
    nix = ["nix", "--extra-experimental-features", "nix-command flakes"]
    # Realize the same locked ISO and dependencies already exercised in the
    # sandbox. Never modify the lock or accept a caller-supplied source/URL.
    subprocess.run(nix + ["build", "--no-write-lock-file", "--no-link", "-L",
                           "path:.#checks.x86_64-linux.installer-preflight"], check=True)
    expression = r'''
      let f = builtins.getFlake (toString ./.);
          p = f.inputs.nixpkgs.legacyPackages.x86_64-linux;
      in {
        python = (p.python3.withPackages (ps: [ ps.jsonschema ])).outPath;
        iso = f.packages.x86_64-linux.iso.outPath;
        qemu = p.qemu_test.outPath;
        firmware = p.OVMF.firmware;
        variables = p.OVMF.variables;
        xorriso = p.xorriso.outPath;
        mkfs = p.e2fsprogs.outPath;
        metadata = f.nixosConfigurations.installer-x86_64.config.system.build.kiriosInstallerMetadata.outPath;
      }
    '''
    tools = json.loads(subprocess.check_output(
        nix + ["eval", "--json", "--impure", "--expr", expression], text=True))
    output = root / "artifacts/online-preflight"
    if output.exists():
        raise SystemExit("Evidence directory already exists; use a fresh remote job.")
    subprocess.run([
        tools["python"] + "/bin/python3", str(root / "tests/vm/boot-iso.py"),
        "--iso", tools["iso"] + "/iso/kirios-installer-x86_64.iso",
        "--qemu", tools["qemu"] + "/bin/qemu-system-x86_64",
        "--firmware", tools["firmware"], "--variables", tools["variables"],
        "--xorriso", tools["xorriso"] + "/bin/xorriso",
        "--metadata", tools["metadata"], "--mkfs", tools["mkfs"] + "/bin/mkfs.ext4",
        "--scenario", "preflight", "--require-online",
        "--preflight-script", str(root / "tests/vm/preflight-check.sh"),
        "--contracts", str(root / "contracts"), "--output", str(output),
    ], check=True)


if __name__ == "__main__":
    main()
