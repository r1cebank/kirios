# ARM64 console-installer qualification

Date: 2026-11-08. M1-07 is **prepared, not accepted**. The configured Linux
runner is x86_64. No native ARM64 Linux runner has been provided. ARM ISO build,
UEFI boot, installation and detached target boot have not run.

## Present boundary

`packages.aarch64-linux.iso` and `nixosConfigurations.installer-aarch64` retain
the pinned upstream minimal ISO, GRUB EFI live boot, NetworkManager and Rust
diagnostics. The ARM metadata stage is
`M1-07-arm-console-unqualified`; metadata validation requires the matching
architecture/stage pair. x86 retains its accepted `M1-06-vm-journal` stage.

ARM help and the console banner state that installation is unqualified.
Kiri Setup advertises write commands only when the corresponding executor was
compiled into its package. Shared plan flags remain visible, but the live
validation/review path still rejects ARM with `E_UNSUPPORTED`, exit 3; accepting
ARM syntax fixtures does not qualify runtime review. ARM packages have neither fixed format nor install
script configured. The root helper's independent x86 architecture guard and the
installed target module's x86 assertion remain intact. Evaluation checks these
boundaries and the absence of KiriOS helper-specific sudo rules on ARM.

The live upstream rescue accounts still have passwordless sudo. A console
operator can invoke upstream rescue tools directly; these product gates do not
restrict trusted rescue root. Never attach physical disks for these tests.
Secure Boot remains unsupported on both architectures. The `arm-vm` host is an
evaluation template, not an installed ARM target. A syntactically valid ARM plan
does not establish write support.

## Prepared diskless boot check

`checks.aarch64-linux.installer-iso-boot` now describes a **native Linux/KVM**
diskless test. It selects QEMU `virt`, host CPU/GIC, the pinned ARM OVMF/AAVMF
firmware and private copied variable seed. It attaches the actual ISO through a
read-only virtio-SCSI CD-ROM with the ARM fallback `BOOTAA64.EFI`. There is no
target disk, direct kernel/initrd boot, host share or SSH backdoor.

The harness rejects a mismatched/non-Linux runner and refuses ARM preflight,
plan and format VM scenarios before creating output or starting QEMU. The ARM
path is restricted to rescue until disk fixtures and installation are qualified.
The intended guest checks cover UEFI, ttyAMA0 console, read-only ISO/tmpfs root,
absence of target disks, diagnostics, hidden unavailable write commands, network
route/gateway, firewall, disabled SSH, metadata equality and clean poweroff.
This test definition has evaluated; its ARM runtime behavior is not verified.

The firmware paths were checked in locked Nixpkgs
`pkgs/applications/virtualization/OVMF/default.nix`: ARM selects
`ArmVirtPkg/ArmVirtQemu.dsc`, prefix `AAVMF`, and the package's `firmware` and
`variables` passthru paths. The locked ISO generator uses `hostPlatform.efiArch`
for the fallback executable. No guessed host firmware path is required.

## Native runner handoff

Preserve [the Mac/Linux workflow](development-workflow.md). The authoritative
source stays on the Mac. A newly authorized ARM runner must have its checkout
and snapshot/job directories under the user's Documents folder. Verify its SSH
host key and public-key authentication outside repository state; do not forward
the SSH agent or copy private keys. Keep the existing x86 runner configuration
until a concrete ARM endpoint is provided.

Required facts: Linux `aarch64`, working Nix daemon/flakes, available disk space,
and QMP-confirmed native KVM access. The architecture-aware workflow doctor
selects `qemu-system-aarch64` and `virt` on ARM; it does not claim ARM firmware
discovery or a guest boot. The smoke check supplies pinned firmware itself.
An ARM Linux VM on the Mac would also need working nested KVM for this test;
macOS architecture alone does not satisfy the Linux gate.

After provisioning and confirming a native ARM runner, these are the prepared
commands from its transferred Documents-scoped source. **They have not run on
ARM**; the second builds the ISO as a dependency and requires Nix's `kvm` system
feature and usable `/dev/kvm`:

```sh
nix --extra-experimental-features 'nix-command flakes' build --no-write-lock-file --no-link --print-out-paths -L path:.#packages.aarch64-linux.iso
nix --extra-experimental-features 'nix-command flakes' build --no-write-lock-file --no-link --print-out-paths -L path:.#checks.aarch64-linux.installer-iso-boot
```

Save the snapshot, source NAR and lock hashes, tool versions, ISO path/size/hash,
firmware and EFI hashes, full QEMU argv and `evidence.json`/console results.
Do not substitute x86 evaluation, a cross-build or emulation for native ARM
acceptance. No hosted CI ARM execution is claimed or automatically scheduled.

## Remaining M1-07 work

1. Qualify the native runner and pass the actual ARM ISO diskless smoke test.
2. Choose the explicit disposable ARM machine/disk fixture using observed
   model/serial/by-id/major:minor facts; retain fresh physical identity checks,
   typed consent, exclusive lock, one-attempt policy and secret boundaries.
3. Implement the ARM installed target/current/recovery closures and narrow root
   executor only after inspecting Limine/kernel/UEFI behavior on that fixture.
   Do not remove the x86 gates as a substitute for this work.
4. Test full confirmed installation, ISO-detached password login/sudo, NAT and
   offline boot, current/previous generation and EFI repair. Repeat refusal,
   sentinel/no-write, credential-redaction and durable interruption checks on
   ARM before enabling its installer or marking M1-07 complete.

Missing ARM runtime evidence blocks ARM readiness; it does not invalidate the
independently accepted fixed x86 installer. Desktop M2 remains a separate gate.
See [the preparation report](../../tests/reports/2026-11-08-m1-07-preparation.md)
for the actual checks performed on this slice.
