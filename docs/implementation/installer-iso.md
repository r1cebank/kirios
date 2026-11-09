# Development Installer ISO

Date: 2026-11-09. Scope: development console rescue and Kiri Setup,
based on the locked upstream minimal installation module. See the
[preflight runbook](preflight.md) and [fixed x86 VM installation](vm-installation.md)
for accepted diagnostics and guarded installation. Native ARM console installation also passes for the matching fixed disposable fixture; desktop remains pending. Upstream
`nixos-install` and manual rescue tools are present; they are not the guarded
KiriOS installation path.

## Outputs and Composition

| Output | Purpose |
|---|---|
| `packages.x86_64-linux.iso` | `iso/kirios-installer-x86_64.iso` |
| `packages.aarch64-linux.iso` | `iso/kirios-installer-aarch64.iso`; evaluation only until a native runner exists |
| `nixosConfigurations.installer-x86_64` / `installer-aarch64` | Live system configurations, separate from installed host templates |
| `nixosModules.installer` | Upstream minimal ISO import with opt-in `kirios.installer.enable` additions |
| `checks.x86_64-linux.installer-iso-boot` | Boots the actual package ISO through UEFI/KVM using its local console |
| `checks.x86_64-linux.installer-preflight` | Boots the same ISO with disposable target/sentinel images; validates probes, offline failure and unchanged disk hashes |
| `checks.aarch64-linux.installer-iso-boot` | Prepared native ARM64 diskless UEFI console test; evaluation only, ARM build/boot not run |

The ISO imports `nixos/modules/installer/cd-dvd/installation-cd-minimal.nix`
from the Nixpkgs revision in [the source policy](sources-and-updates.md). It does
not import installed-system core/Home Manager, storage templates or Limine
configuration. It keeps the stock upstream kernel/hardware support and
NetworkManager, adds DNS/TLS/hardware diagnostic tools, and includes
`/etc/kirios/installer-help.txt`, `/etc/kirios/installer-source.json` and the public
`/etc/kirios/installer-flake.lock`. Kiri Setup starts on tty1; other consoles
retain the rescue shell.

Source metadata records the exact input commits, SHA-256 of `flake.lock`, source
NAR hash, architecture and current implementation stage. There is no private
builder address, user credential, signing key or local source path in it. This
is development provenance, not an authenticated release manifest or an
complete target-source authentication gate. M1-02 validates metadata structure,
lock digest and matching revisions, and checks fixed source/cache HTTPS access. Source hashes include documentation, so
later documentation changes can produce a different ISO; use the acceptance
report's exact snapshot and artifact hash when reproducing an observation.

## Boot and Access Policy

The live image is **UEFI only**, using the pinned upstream **GRUB EFI** ISO
generator. BIOS boot is disabled. The upstream EFI menu can also offer recovery
entries; its presence is not evidence that those paths were tested. Installed
KiriOS continues to use **Limine**, as selected in [ADR 0008](../adr/0008-limine-bootloader.md).

**Secure Boot must be disabled.** This image has no project-enrolled signing
chain. The unsigned development boot path is not accepted on firmware enforcing
an unrelated trust database. Installed-system Limine Secure Boot is also
unqualified. No shim, firmware key enrollment, private signing key or automatic
firmware-policy change is implemented.

Secure Boot support needs a separately reviewed design: selected live and
installed boot chains; owner-managed signing keys kept outside Git/store;
authenticated kernel/initrd and update coverage; enrollment and revocation;
and recovery with enforcement enabled. Acceptance must boot the released ISO
with enforcement enabled, reject a tampered payload, then prove installation,
update and recovery. A signed first-stage executable alone is insufficient.
This work remains open before claiming Secure Boot compatibility; the current
slice does not silently add it to the supported platform matrix.

The upstream local `nixos`/`root` rescue accounts have empty passwords and the
autologin `nixos` account has passwordless sudo and local Nix trust. Access to the
console grants root control. This is an ephemeral rescue image, not the locked
account policy of installed host templates. SSH is explicitly disabled; there
is no test-only network login/backdoor. Firewall remains enabled. RAID automatic
assembly is disabled and forced ZFS pool imports are disabled. These settings
are not a guarantee against a human invoking destructive rescue commands.

Do not attach physical disks while developing this image. No target disk is
attached in the M1-01 smoke test. This is boot evidence, not proof of disk guards,
an install, offline target boot, generation recovery, Wi-Fi or physical hardware.

## Build and Test from the Mac

Use [the remote workflow](development-workflow.md). The source/Git remains on
the Mac; all Linux jobs remain under the existing Documents clone. After sync:

```sh
python3 scripts/dev/remote.py start -- nix --extra-experimental-features 'nix-command flakes' build --no-write-lock-file --no-link --print-out-paths -L path:.#packages.x86_64-linux.iso
python3 scripts/dev/remote.py start -- nix --extra-experimental-features 'nix-command flakes' build --no-write-lock-file --no-link --print-out-paths -L path:.#checks.x86_64-linux.installer-iso-boot
python3 scripts/dev/remote.py start -- nix --extra-experimental-features 'nix-command flakes' flake check --no-write-lock-file --no-build --all-systems path:.
```

The smoke check builds the ISO as a dependency; a separate build first is
optional. It uses pinned `qemu_test`, OVMF firmware/variable seed, xorriso and
Python, with an explicit KVM requirement. Its full QEMU argv and tool/firmware
hashes are saved in `evidence.json`. There is no `-kernel`, direct initrd or
test-instrumented replacement image. The only media are read-only firmware,
disposable firmware variables and the real read-only CD-ROM; user-mode network
has no forwarded host port or shared source directory.

The check extracts the ISO's actual GRUB configuration and fallback EFI binary,
records their hashes/El Torito information, boots a fresh UEFI state, uses
upstream serial autologin, and checks EFI presence, read-only ISO/tmpfs root,
absence of target disks, diagnostic commands, time-service availability,
NetworkManager/default route and a ping to the emulated gateway. It compares
guest metadata to the flake output, checks SSH is inactive and firewall active,
then requests poweroff and requires QEMU exit zero. External DNS/TLS/NTP servers
are not acceptance dependencies; synchronization state is recorded, not assumed.

The current smoke reaches poweroff but logs a failure to unmount the read-only
`/iso` medium during shutdown. Its cause remains undiagnosed; this does not
qualify target-disk unmount/eject safety. Track it during the later M1 completion
path. See [M1-01 evidence](../../tests/reports/2026-11-07-m1-01-installer-iso.md)
for exact tested snapshots, artifact hashes and limitations.

The Nix result contains `evidence.json`, `serial.log`, `qemu.log`, `grub.cfg`,
`BOOTX64.EFI` and `eltorito.txt`. Keep ISO and firmware binaries on Linux; fetch
only small, reviewed evidence through a job working directory when needed.
Full `nix flake check` includes both expensive ISO checks on x86_64. CI's
evaluation job builds the Rust tools and light checks; trusted manual dispatch
runs foundation, ISO boot and preflight tests. A workflow definition is not a completed hosted CI run.

Native ARM fixed-VM qualification passed ISO rescue/preflight/plan/format, offline installation, detached Limine current/offline/previous boots, EFI repair and failure/interruption diagnosis; see [M1-07 acceptance](../../tests/reports/2026-11-08-m1-07-acceptance.md) and [the ARM runbook](arm-installer.md). The stage is `M1-07-arm-vm-journal`, with matching native source/plan architecture and the same exact disposable disk guards. The earlier `M1-07-arm-console-unqualified` evidence is historical. Tests use pinned AAVMF, read-only optical `BOOTAA64.EFI`, native KVM and ttyAMA0, verifying the target before fixed QMP sentinel attachment on every boot. The Ubuntu Nix build user lacks KVM permission, so packages/ISO build in the sandbox and the pinned VM harness runs as the SSH user outside it; the sandboxed ARM VM derivation did not pass. Physical/general hardware, desktop and Secure Boot remain unqualified.