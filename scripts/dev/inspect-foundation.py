#!/usr/bin/env python3
"""Collect small M0 evidence on Linux; run through remote.py in a synced job."""

import hashlib
import json
import os
from pathlib import Path
import re
import subprocess


NIX = ["nix", "--extra-experimental-features", "nix-command flakes"]


def nix(*args):
    return subprocess.check_output(NIX + list(args), text=True).strip()


def main():
    query = """hosts: builtins.mapAttrs (_: host: let c = host.config; in {
      system = c.nixpkgs.hostPlatform.system;
      toplevel = c.system.build.toplevel.drvPath;
      kernel = c.boot.kernelPackages.kernel.version;
      bootloader = c.system.boot.loader.id;
      limine = c.boot.loader.limine.package.version;
      steam = c.programs.steam.enable;
      drivers = c.services.xserver.videoDrivers;
      experimental = c.kirios.capabilities.allowExperimentalKernel;
      ssh = c.services.openssh.enable;
      userPasswordUnset = c.users.users.kirios.password == null
        && c.users.users.kirios.hashedPassword == null;
    }) hosts"""
    hosts = json.loads(nix("eval", "--no-write-lock-file", "--json",
                           "path:.#nixosConfigurations", "--apply", query))
    graph = subprocess.check_output(
        ["nix-store", "--query", "--requisites", hosts["arm-vm"]["toplevel"]],
        text=True,
    ).splitlines()
    forbidden = [path for path in graph if re.search(
        r"-(steam-unwrapped|steam-[0-9]|nvidia-x11|nvidia-open|linux-cachyos|linux-zen)", path
    )]
    if forbidden:
        raise RuntimeError("Forbidden ARM derivation dependencies: " + repr(forbidden))

    evaluation = nix("build", "--no-write-lock-file", "--no-link", "--print-out-paths",
                     "path:.#checks.x86_64-linux.evaluation")
    vm = nix("build", "--no-write-lock-file", "--no-link", "--print-out-paths",
             "path:.#checks.x86_64-linux.foundation-vm")
    copied = {}
    for path in Path(vm).rglob("*"):
        if path.is_file() and path.name in {"limine.conf", "network.txt"}:
            content = path.read_text()
            if "/Users/" in content or "/home/" in content:
                raise RuntimeError("Unexpected home path in exported guest configuration")
            copied[str(path.relative_to(vm))] = {
                "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
                "content": content,
            }
    if {Path(name).name for name in copied} != {"limine.conf", "network.txt"}:
        raise RuntimeError("Missing guest evidence files")

    result = {
        "hosts": hosts,
        "armDerivationGraphEntries": len(graph),
        "armForbiddenDependencies": forbidden,
        "evaluation": json.loads(Path(evaluation).read_text()),
        "evaluationOutput": evaluation,
        "vmOutput": vm,
        "vmOutputNarHash": nix("hash", "path", vm),
        "copiedGuestFiles": copied,
        "lockSha256": hashlib.sha256(Path("flake.lock").read_bytes()).hexdigest(),
        "linux": os.uname().release,
        "nixVersion": subprocess.check_output(["nix", "--version"], text=True).strip(),
    }
    Path("m0-evidence.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
