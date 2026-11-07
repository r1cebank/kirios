# M0 Foundation Operations

M0 implements a minimal console system, not the installer or desktop. Read the
[remote workflow](development-workflow.md) before running these commands. Source
and Git stay on the Mac; execute Nix commands in a Linux snapshot using the helper.

## Outputs and ownership

`flake.nix` is the dependency entrypoint. `flake.lock` pins Nixpkgs and Home Manager
26.05 plus Disko. Both Home Manager and Disko follow the single Nixpkgs input.
Disko is pinned for M1 but is not imported or executed by M0.

- `nixosConfigurations.{vm-test,arm-vm,xps,thinkstation}` evaluate complete systems.
- `nixosModules.{core,capabilities,uefi,virtualMachine,templateStorage}` expose
  opt-in capabilities. Hosts select identity and capabilities.
- `checks.<system>.{evaluation,format,workflow}` and `devShells.<system>.default`
  cover both `x86_64-linux` and `aarch64-linux`.
- `checks.x86_64-linux.foundation-vm` boots and reboots an instrumented disposable
  guest through Limine under UEFI; it checks local networking and console login.

There are no ISO or product CLI outputs yet; M1/M2 own those working slices.
The dev shell contains pinned Nix formatting/lint tools, Python, Git, shellcheck
and shfmt. Nix/KVM must be available on the Linux runner before entering it.

The flake owns system defaults and the integrated Home Manager activation graph.
`home.stateVersion` and `system.stateVersion` stay at the initial 26.05 compatibility
baseline. Home Manager currently manages no desktop or runtime preferences. User
passwords belong to runtime account provisioning; no account secret is in Nix.
SSH is disabled, the firewall is enabled and sudo requires authentication.

## Templates and test isolation

All four outputs are evaluation templates. `templateStorage` uses documented
placeholder labels `KIRIOS_ROOT`/`KIRIOS_ESP`, not observed disk identity. The
physical hosts intentionally have no inferred GPU, wireless, disk UUID or vendor
driver configuration. Do not deploy these templates to physical machines.

The VM check imports `vm-test`, disables its placeholder storage and lets the
upstream NixOS test framework create the disposable filesystem/ESP and image.
It explicitly sets `useBootLoader = true`, `useEFIBoot = true` and
`directBoot.enable = false`. It carries the host's owner-only ESP mount policy
through `virtualisation.fileSystems`, because upstream VM composition replaces
the ordinary `fileSystems` tree. The guest uses the stock Nixpkgs kernel; the
CachyOS kernel runs only on the outer development host.

Only the test image enables automatic login for the unprivileged `kirios` account
and the upstream test driver's root console channel. Neither belongs in an ISO
or deployed system. Production-template accounts remain locked until runtime
provisioning. Test networking reaches the QEMU user-network gateway; M0 does not
claim Wi-Fi, external DNS/TLS or installer networking qualification.

The Nix builder runs the VM check in its sandbox using disposable image files.
No physical block device, remote user's Documents data, SSH key or host home
directory is attached to the guest. High-volume logs and images stay outside Git.
The test's output directory retains the test log and copied Limine/network files.

## Run the checks

From the Mac, sync and dispatch commands individually; inspect each returned job
with `status` and `logs`, and require its actual exit code to be zero:

```sh
python3 scripts/dev/remote.py sync
python3 scripts/dev/remote.py start -- nix --extra-experimental-features 'nix-command flakes' flake check --no-write-lock-file --no-build --all-systems path:.
python3 scripts/dev/remote.py start -- nix --extra-experimental-features 'nix-command flakes' build --no-write-lock-file --no-link --print-out-paths -L path:.#checks.x86_64-linux.evaluation path:.#checks.x86_64-linux.format path:.#checks.x86_64-linux.workflow
python3 scripts/dev/remote.py start -- nix --extra-experimental-features 'nix-command flakes' flake check --no-write-lock-file -L path:.
```

The last command builds all native checks, including the boot test. It requires
working KVM and sufficient storage; ARM evaluation is separate from ARM execution.
The evaluation check forces all four toplevel derivations and tests that unsupported
Steam/NVIDIA/experimental-kernel selections fail with the intended assertions.
Changing the baseline kernel without the explicit flag is also rejected.

For a source formatter, invoke the explicit path flake, then fetch/review changed
files. In a Git-free snapshot, plain `nix fmt` may discover the outer anchor Git
checkout and omit untracked snapshot files:

```sh
python3 scripts/dev/remote.py start -- nix --extra-experimental-features 'nix-command flakes' run --no-write-lock-file path:.#formatter.x86_64-linux -- flake.nix modules/core/common.nix
```

Supply the other modified `.nix` paths as needed. Checks never rewrite the lock.
For deliberate input updates, see [dependency policy](sources-and-updates.md).

## CI boundary

CI uses GitHub-hosted `ubuntu-24.04`, read-only repository permissions, immutable
action SHAs and checkout without persisted Git credentials. Pushes/PRs evaluate
both architectures and build only native evaluation/format/workflow checks.
The VM job is restricted to explicit `workflow_dispatch` on `main`; no untrusted
PR is sent to the personal Linux host or a self-hosted runner. Hosted KVM access
is checked and a missing capability fails the job. Defining CI locally is not
evidence of a successful GitHub run.

M1 follows only after the M0 report records a passing real boot. Generation
recovery, Btrfs/LUKS, installation, Secure Boot and ARM runtime remain later gates.

For a small evidence bundle after passing checks, run
`python3 scripts/dev/inspect-foundation.py` through the remote job helper, then
fetch `m0-evidence.json`. This reads evaluated hosts, inspects the ARM derivation
graph, realizes the evaluation/VM test outputs and records hashes plus copied
guest configuration. It does not install to disks or change the Mac tree.
