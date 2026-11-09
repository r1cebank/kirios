# ARM64 console-installer qualification

Date: 2026-11-09. M1-07 **passed native fixed-VM acceptance** on the provided Ubuntu 24.04 ARM64 Parallels VM. Native ISO construction, guarded offline installation, detached Limine boots, EFI repair, credential audits and failure/interruption diagnosis pass. See [M1-07 acceptance](../../tests/reports/2026-11-08-m1-07-acceptance.md) and [ADR 0016](../adr/0016-native-arm-fixed-vm-installer.md). This is console qualification; general ARM hardware and graphics remain separate.

## Fixture and product boundary

The observed ARM target matches the existing fixed VM policy: `/dev/sda`, major/minor `8:0`, model `QEMU HARDDISK`, serial `KIRIOS_TARGET_01`, 17,179,869,184 bytes, sole by-id `/dev/disk/by-id/scsi-0QEMU_QEMU_HARDDISK_KIRIOS_TARGET_01`, blank and unused. A separate 128 MiB ext4 sentinel is ineligible. Full target/sentinel hashes remained unchanged during the initial read-only test. No host block devices are attached.

The accepted fixed fixture uses the same bounded root executor, narrow no-argument sudo helpers, exact confirmation, independent fresh disk observations, final exclusive device open, operation lock and one-attempt policy as x86. Both source and plan must match the native architecture, with KVM/UEFI and the live tmpfs/read-only ISO. Credential input stays in protected runtime memory/pipe and shadow; it is not a Nix value, argument or exported evidence field. Partial layouts remain ineligible; the redacted journal provides diagnosis, never resume authority.

`nixosConfigurations.arm-vm-install` and `arm-vm-recovery` are the fixed installed ARM targets. `arm-vm` remains an evaluation template. ARM metadata is `M1-07-arm-vm-journal`; x86 retains `M1-06-vm-journal`. Metadata validation requires the matching architecture/stage pair. The initial pre-write ISO used `M1-07-arm-console-unqualified`; its historical results do not qualify the later write candidate.

Live media uses pinned upstream minimal NixOS and GRUB EFI. Installed systems use upstream Limine with `BOOTAA64.EFI` on ARM (`BOOTX64.EFI` on x86). Secure Boot remains unsupported. The live rescue accounts retain upstream passwordless sudo; a trusted console root can invoke upstream tools directly. Product guards do not restrict rescue root. Never attach physical disks for these tests. Graphics, general ARM hardware and the M2 desktop are separate gates.

## Native runner and sandbox boundary

Preserve [the Mac/Linux workflow](development-workflow.md): Mac source/Git authority, remote checkouts and jobs only under the user's Documents folder, strict known-host public-key SSH, no agent forwarding or copied private keys. The ignored mode-0600 `artifacts/remote/hosts/{x86,arm}.json` files preserve runner selections. Restore the matching private configuration, then sync before starting another job. Do not query a job on the wrong host.

The Ubuntu runner has Linux `aarch64`, eight CPUs, about 16 GiB RAM and working KVM for the SSH user. Host QEMU 8.2.2 passes the workflow doctor's QMP acceleration check. Acceptance uses pinned QEMU 10.2.4 and AAVMF 202602, not the host QEMU or guessed firmware paths. The locked OVMF package selects `ArmVirtPkg/ArmVirtQemu.dsc`; its `firmware` and `variables` passthru supply `AAVMF_CODE.fd` and `AAVMF_VARS.fd`.

The first sandboxed smoke derivation failed before guest boot because its Nix build user cannot open `/dev/kvm`. Preserve that failure. Package/closure/ISO builds stay in the Nix sandbox; actual VM acceptance runs the same repository harness as the SSH user, using the identical pinned tool/ISO paths. Device permissions, Nix trust/sandbox settings and host sudo policy are unchanged. Do not report the sandboxed VM derivation as passed.

QEMU uses `virt,accel=kvm,gic-version=host`, native host CPU, two vCPUs/3 GiB RAM for ISO checks and four vCPUs/4 GiB preallocated private RAM for installed scenarios, ttyAMA0, copied private firmware variables and read-only virtio-SCSI optical ISO. Rescue attaches no target. Subsequent scenarios create fresh raw target/sentinel files. Each boot starts with the target alone; after verifying its serial at `/dev/sda`, the harness attaches the sentinel through fixed QMP `device_add`, waits for discovery and records the control command. This prevents the observed concurrent SCSI enumeration race without relaxing the product guard. Installed boots detach the ISO. No direct kernel/initrd, shared directory, SSH backdoor or installed autologin is added. The harness refuses non-Linux or cross-architecture runners before creating output.

## Acceptance sequence

Keep Cargo output and all test outputs outside the source until Nix evaluation/build finishes, so the embedded complete source NAR remains exact. Build `packages.aarch64-linux.iso` and the native format/evaluation/workflow/schema checks with unchanged pins. Require `nix flake check --no-build --all-systems`, native Clippy with warnings denied and Rust/CLI tests.

Run `tests/vm/boot-iso.py --system aarch64-linux` with the built ISO and pinned QEMU/AAVMF/xorriso/metadata/mkfs paths for `rescue`, `preflight`, `plan` and `format`. Run `tests/vm/install-iso.py --system aarch64-linux` against that same ISO for `success`, `failed-install` and `power-cut`. Full invocations, artifact hashes and outcomes belong in the acceptance report. In a correctly configured KVM build sandbox, the equivalent flake check outputs exist for both architectures; their existence/evaluation is not execution evidence.

Require confirmed offline install, real password login/sudo, ISO-detached current/offline/previous cold boots, source/lock/mount/account checks, synthetic NAT, missing-EFI repair and repaired cold boot. Repeat refused consent/source/disk/privilege/lock/retry cases, malformed journal/corrupt closure refusal, credential/hash redaction, actual stage failure and synced-checkpoint power cut. Retrieve the interrupted journal with strict `ro,rescue=nologreplay`, verify UUID/source identity, reject partial-state retry and compare whole target/sentinel hashes. Preserve the x86 formatter/install/interruption regression after shared changes.

No native ARM acceptance is inferred from x86 evaluation or emulation. No hosted ARM CI, physical disk installation, in-place reboot, different-kernel recovery, Wi-Fi or desktop readiness is claimed. See [historical preparation](../../tests/reports/2026-11-08-m1-07-preparation.md) for the earlier disabled-write slice.
