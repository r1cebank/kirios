# Remote Linux Readiness: 2026-11-07

Status: SSH, Documents checkout, Nix daemon and diskless nested KVM verified. M0 has not started and no product build/boot gate has passed. Initial observations and the failed KVM diagnosis below are historical; the final update records resolution.

## Observed Environment

- CachyOS Linux, `Linux 7.3.1-1-cachyos x86_64`, running as a KVM guest.
- 8 vCPUs. Initial memory was approximately 4 GiB; after the user updated the VM, `/proc/meminfo` reported `16366664 kB` total memory, approximately 16 GiB.
- Approximately 307 GiB free on the filesystem containing the user's home.
- The updated guest CPU exposes `vmx` and `hypervisor`; previously only `hypervisor` was exposed.
- `/dev/kvm` is absent. `modinfo -F filename kvm_intel` succeeds and reports the running kernel's module file. Module loading and successful KVM use remain untested.
- The `kvm` group exists; the SSH user's observed group list does not include it.
- Git, curl, rsync, Python, sudo and module-management tools are available. Nix, QEMU, Rust and the planned formatting/check tools are absent.
- `sudo -n true` fails: privileged setup requires authentication outside the current noninteractive SSH session. No password was requested through chat or recorded.

The private SSH address and authentication details are deliberately excluded from this report.

## Read-Only Checks

Run through authenticated SSH using `bash -s`, with no remote changes during inspection:

```sh
uname -srm
cat /etc/os-release
id
getconf _NPROCESSORS_ONLN
sed -n '/^MemTotal:/p' /proc/meminfo
systemd-detect-virt
modinfo -F filename kvm_intel
getent group kvm
pacman -Si nix qemu-system-x86 qemu-img edk2-ovmf
df -h . /tmp
```

All four requested package names were found in the host's configured `extra` repository. A Python read of `/proc/cpuinfo` checked the `vmx`, `svm` and `hypervisor` flags; a path existence check confirmed `/dev/kvm` is absent. `sudo -n true` was tested without prompting and returned failure.

## Checkout

Checked for parent AGENTS.md guidance and an existing checkout before mutation. No existing checkout was found at the requested location. Created the Documents directory if absent and ran:

```sh
git clone https://github.com/r1cebank/kirios.git "$HOME/Documents/kirios"
git -C "$HOME/Documents/kirios" status --short --branch
git -C "$HOME/Documents/kirios" log -1 --format='%h %s'
```

Observed: clone succeeded; clean `main` tracking `origin/main`; revision `7c151c4` (`docs: add KiriOS specifications and implementation plan`). No clone was created at `$HOME/kirios`.

## Required Setup Before Resuming

The following are proposed commands for the user to run interactively on the CachyOS guest; they have **not been executed** by this session:

```sh
sudo pacman -S --needed nix qemu-system-x86 qemu-img edk2-ovmf
sudo systemctl enable --now nix-daemon.socket
sudo modprobe kvm_intel
sudo usermod -aG kvm "$(id -un)"
```

Package names were verified against the host's repository metadata. The Arch Nix package includes `nix-daemon.socket`; see its [package file list](https://archlinux.org/packages/extra/x86_64/nix/files/). Review the package transaction before accepting it. Authentication happens in the user's own terminal, without granting broad passwordless sudo.

Reconnect SSH afterward to refresh supplementary group membership. Then verify Nix/store access, actual QEMU/KVM startup, firmware paths and source/cache connectivity before starting M0. Pass flake experimental features per command initially; no global Nix configuration change is required by these instructions.

No packages, kernel modules, group memberships, services, disk layouts or firmware settings were changed by this session. Only the user-owned Documents checkout was created. These pending host setup steps do not partition or format disks.

## Post-Install KVM Diagnostic Update

The user ran prerequisite setup and reported `modprobe: ERROR: could not insert 'kvm_intel': Input/output error`. The user identified the outer hypervisor as Proxmox; the physical CPU vendor and Proxmox node configuration are not yet known.

Read-only follow-up confirmed:

- Nix 2.35.4, QEMU 11.1.3 and qemu-img 11.1.3 are installed.
- `nix-daemon.socket` is active. `nix --extra-experimental-features 'nix-command flakes' store ping --store daemon` reaches the daemon as an untrusted client (exit 0); it warns that `ping` is deprecated in favor of `info`. No broader Nix trust was granted.
- The guest still reports `QEMU Virtual CPU version 2.5+` and a generic Intel CPU identity, with `vmx` exposed. This is not proof of the physical host's CPU vendor or working nested virtualization.
- The base `kvm` module is loaded, `kvm_intel` is not, and `/dev/kvm` remains absent.
- Filtered current-boot kernel logs show KVM guest detection but no specific explanation of the module insertion failure. No custom KVM `options`, `blacklist` or `install` directive was found in effective modprobe configuration.

The next hypothesis to test is incomplete nesting/CPU-feature exposure from Proxmox. Inspect the outer host's appropriate KVM `nested` parameter and configure this guest for host CPU passthrough; fully shut down/start the guest to apply the CPU change. Do not assume this is a confirmed root cause, and do not unload the physical host's KVM modules while it is running VMs. Recheck the guest's actual CPU vendor before choosing `kvm_intel` or `kvm_amd`.

Primary references: [kernel nested KVM guide](https://docs.kernel.org/virt/kvm/x86/running-nested-guests.html) and [QEMU CPU model guide](https://www.qemu.org/docs/master/system/i386/cpu.html). No Proxmox configuration or remote kernel settings were modified during diagnosis.

## Final Readiness Update

After the user changed the Proxmox VM configuration and restarted it, the guest reports `Intel(R) Core(TM) 3 N350`, `vmx`, membership in `kvm`, and accessible `/dev/kvm`. A diskless QEMU process started with `-accel kvm -cpu host -machine q35 -m 128 -nodefaults -display none -S -qmp stdio`. QMP `query-kvm` reported both `present` and `enabled` true; the process quit normally (exit 0). Nix daemon access also passed.

The user then requested the Mac-agent/remote-Linux workflow be established before product code. [The workflow report](2026-11-07-remote-workflow.md) records subsequent snapshot/job/artifact tests and a tiny native Nix build. This readiness result does not claim a booted NixOS guest, Limine validation, ISO installation or M0 completion.
