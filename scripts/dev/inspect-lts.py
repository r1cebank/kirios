#!/usr/bin/env python3
"""Inspect a fixed public LTS candidate without changing KiriOS inputs or trust.

Run through remote.py on Linux. This evaluates configuration and package
availability only; it neither builds the candidate nor establishes vendor coverage.
"""

import hashlib
import json
from pathlib import Path
import subprocess


CANDIDATE = "github:Cyberus-Linux/nixpkgs/f570da55f920270253277e4b75d36d995b453461"
INSPECT = r'''
  h: let
    p = h.pkgs;
    c = h.config;
    names = [ "limine" "hyprland" "uwsm" "quickshell" "mesa"
              "pipewire" "networkmanager" "curl" "rustc" ]
      ++ p.lib.optionals (p.stdenv.hostPlatform.system == "x86_64-linux")
        [ "steam" "gamescope" "gamemode" ];
  in {
    system = p.stdenv.hostPlatform.system;
    release = c.system.nixos.release;
    distroName = c.system.nixos.distroName;
    vendorName = c.system.nixos.vendorName;
    kernel = c.boot.kernelPackages.kernel.version;
    substituters = c.nix.settings.substituters;
    trustedPublicKeys = c.nix.settings.trusted-public-keys;
    packages = builtins.listToAttrs (map (name: {
      inherit name;
      value = if builtins.hasAttr name p then {
        available = true;
        version = (builtins.getAttr name p).version or null;
      } else { available = false; version = null; };
    }) names);
  }
'''


def main():
    root = Path(__file__).resolve().parents[2]
    lock = root / "flake.lock"
    before = hashlib.sha256(lock.read_bytes()).hexdigest()
    results = {"candidate": CANDIDATE, "evaluationOnly": True, "configurations": {}}
    for name in ["installer-x86_64", "installer-aarch64"]:
        command = ["nix", "--extra-experimental-features", "nix-command flakes",
                   "eval", "--json", "--no-write-lock-file", "--override-input",
                   "nixpkgs", CANDIDATE, "path:.#nixosConfigurations." + name,
                   "--apply", INSPECT]
        result = subprocess.check_output(command, cwd=root, text=True)
        results["configurations"][name] = json.loads(result)
    after = hashlib.sha256(lock.read_bytes()).hexdigest()
    if before != after:
        raise SystemExit("Unexpected lockfile modification during read-only evaluation")
    results["unchangedLockSha256"] = after
    output = root / "artifacts/lts-evaluation/inspection.json"
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(results, indent=2, sort_keys=True) + "\n")
    print(json.dumps(results, sort_keys=True))


if __name__ == "__main__":
    main()
