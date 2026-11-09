# ADR 0016: Native ARM64 fixed-VM installation

Date: 2026-11-08. Accepted: 2026-11-09 for the fixed native ARM VM. [Acceptance evidence](../../tests/reports/2026-11-08-m1-07-acceptance.md) records installation, detached boots/repair, fault tests and complete x86 regression.

## Decision

Extend the existing disposable KVM/UEFI installer to native `aarch64-linux` using the same independently observed disk fixture. The first native ARM ISO boot and read-only preflight observed `/dev/sda`, major/minor `8:0`, model `QEMU HARDDISK`, serial `KIRIOS_TARGET_01`, exactly 16 GiB and the sole expected SCSI by-id alias. Whole-image target and sentinel hashes were unchanged. This evidence precedes the ARM write implementation; parser fixtures or evaluation alone did not authorize it.

Keep one executor and one layout policy. Architecture must match the verified ISO source and plan, and both supported architectures still require Linux, KVM, UEFI, the live tmpfs/read-only ISO, the live account boundary and the exact blank disposable disk. Preserve bounded input, fresh independent identity checks, exclusive block open, lock, one-attempt marker, exact typed consent, closure verification, protected runtime credentials and fail-closed partial-state handling. No physical device, arbitrary disk path, shell command or general hardware profile becomes supported.

The x86 regression reproduced the historical intermittent preparation failure: concurrent SCSI discovery placed the sentinel at `/dev/sda` and target at `/dev/sdb`. The guard correctly refused before writes. The harness now boots with the target disk alone, verifies its serial at `/dev/sda`, then attaches the already-opened disposable sentinel backend through QMP and waits for guest discovery before any product operation. Repeat this sequence on every cold boot. Record the QMP command with full boot arguments and preserve whole sentinel hashes. No kernel enumeration setting or executor identity rule is relaxed. The small QMP helper exposes only this fixed test-fixture attachment and rejects missing/error replies.

Build ARM current and initial recovery closures as `nixosConfigurations.arm-vm-install` and `arm-vm-recovery`; retain the existing x86 output names. The `arm-vm` output remains an evaluation template. Both installed fixtures use upstream Limine and the stock pinned kernel. Select the installed fallback executable through the pinned platform's `efiArch`: `BOOTAA64.EFI` on ARM and `BOOTX64.EFI` on x86. The live ISO continues to use upstream GRUB EFI. Secure Boot remains unsupported.

ARM QEMU uses `virt`, native host CPU/GIC, pinned AAVMF, private firmware variables, virtio-SCSI raw target/sentinel image files, a read-only optical ISO and ttyAMA0. Require native matching Linux before creating VM output. General ARM computers, physical disks, graphics and a desktop are outside this acceptance.

## Runner privilege boundary

On the provided Ubuntu ARM runner the SSH user can create KVM VMs and QMP confirms acceleration. Nix's sandboxed build user cannot open `/dev/kvm`; its first ISO smoke derivation failed before guest startup. Keep that failed result. Build packages, closures and ISO in the existing Nix sandbox, then execute the repository's same VM harness as the authorized SSH user with the identical pinned QEMU, firmware and actual ISO. Do not broaden device permissions, disable the Nix sandbox or grant general passwordless sudo. Record full commands, source/artifact hashes and this execution boundary. A passed user-level harness does not mean the sandboxed VM derivation passed.

## Acceptance

Require native Clippy/tests, format/schema/workflow checks and both-architecture evaluation. Boot the actual ARM ISO diskless and with read-only preflight, then exercise plan/consent and formatter refusals, offline confirmed installation, ISO-detached current/offline/previous generation boots with real password login/sudo, EFI repair and a repaired cold boot. Repeat malformed journal/corrupt closure refusals, protected credential audits, actual stage failure and synced-checkpoint power cut, strict read-only no-log-replay journal retrieval and partial-layout retry refusals. Compare complete negative target hashes and all sentinel hashes. Run x86 formatter/install/interruption regressions after shared executor changes.

Link exact source, commands, failures, results and remaining limits from [the ARM runbook](../implementation/arm-installer.md). Do not infer desktop, in-place reboot, kernel-upgrade recovery or general resumability from these cold-boot fixtures.

QMP protocol reference: [official specification](https://www.qemu.org/docs/master/interop/qmp-spec.html) and [device_add reference](https://www.qemu.org/docs/master/interop/qemu-qmp-ref.html#command-device_add), consulted 2026-11-08. Actual pinned-QEMU execution remains the acceptance authority.

## ARM full-image verification cost

The nested ARM guest's buffered raw-device reads made the first complete 16 GiB hash exceed the original formatter deadline. A read-only benchmark compared GNU and OpenSSL SHA-256 on 128 MiB: equal digests, approximately 2.6–2.8 seconds dominated by system I/O. Direct 16 MiB reads through GNU `dd` completed the entire 16 GiB hash in 26.364 seconds and matched the host's complete SHA-256. Use `dd if=/dev/sda iflag=direct bs=16M status=none | sha256sum` for ARM harness target checks under strict pipeline failure handling. Keep complete reads, SHA-256 and all equality checks; x86 commands and product behavior remain unchanged. Do not sample sectors or replace a digest with timing/size alone.

Reviewed the actual pinned Linux 6.18.60 [block read path](https://github.com/gregkh/linux/blob/v6.18.60/block/fops.c) and [writeback helper](https://github.com/gregkh/linux/blob/v6.18.60/mm/filemap.c): a direct block read invokes `kiocb_write_and_wait`, which waits on the overlapping cached range before issuing direct I/O. This change does not deliberately hide pending buffered disk writes from the refusal checks. The power-cut observer still performs no target flush; the existing product filesystem-sync checkpoint remains unchanged.

## Bounded closure verification

Sequential verification exceeded the original ARM password-prompt wait. The first four-worker attempt used one process per manifest path (671 processes) and still failed during preparation on the ARM runner. A diskless four-vCPU benchmark using batches of at most 64 paths verified the complete manifest in 20.034 host seconds; deliberate corruption then returned GNU xargs exit 123 in four guest seconds. No target disk was attached.

The fixed preparation script explicitly depends on GNU findutils and invokes at most four `nix-store --verify-path` workers, with at most 64 immutable manifest paths per child. Every manifest path must pass on every attempt before credentials or destructive review. Any child failure makes xargs and the strict root stage fail. No verification cache, sampling, skipped object or caller-selected worker/command argument is added. The pinned [Nix 2.34.9 implementation](https://github.com/NixOS/nix/blob/2.34.9/src/nix/nix-store/nix-store.cc#L771-L795), reviewed 2026-11-09, hashes each supplied path as a NAR and returns failure on a mismatch. Repeat actual corrupt-closure/no-write acceptance and both native suites after this shared change.

The product already enforces a 600-second preparation limit. Align harness preparation waits with that limit plus 30 seconds for overhead, detect an early refusal only after its complete newline-terminated exit marker, and retain the three-minute consent deadline. Use four vCPUs for ARM installed-system scenarios; x86 remains at two. No product timeout is extended.

## Device readiness and test provenance

One four-vCPU boot failed sentinel discovery before product preparation. A read-only two/four-vCPU diagnostic found the sentinel before its optional SCSI rescan in both cases; the initial failure was not reproduced. The ARM installed harness waits up to thirty seconds for the exact sentinel serial instead of ending its wait when the block node first appears. Retain the final identity assertion and device diagnostics. No rescan, product guard or x86 discovery change is added. Keep the failed observation as a runner/harness limitation.

The upstream [lsblk manual](https://man7.org/linux/man-pages/man8/lsblk.8.html) documents that newly added devices may not yet have complete udev information. This supports waiting for identity readiness but does not establish the cause of that unreproduced failure.

A targeted harness diagnostic may reuse an already built ISO when a manifest comparison proves that every product/configuration file is unchanged and only documentation plus the named harness file differ. Record ISO/build source NAR separately from harness source NAR, commands and both job IDs. Do not label those whole sources identical. Final shared product changes require new native ISO/acceptance runs on both architectures.

## Combined execution bounds

The final-product ARM run passed pre-write tests and began confirmed target writes, then exceeded the outer 600-second completion wait. Formatting and installation already have separate product limits of 180 and 600 seconds. The ARM harness permits their sum plus 30 seconds (810); it does not change either product stage or the consent deadline. Retain the failed attempt. An 8 GiB experiment still failed during preparation, with 7,478 MiB available in the guest at failure; increased memory did not qualify installation. Return to four vCPUs and the original 4 GiB fixture, retaining case elapsed times, all disk/hash/credential checks and bounded early-refusal diagnostics. A same-VM full-fixture comparison passed exact-script verification before and after the complete target hash (61.162 and 81.874 seconds); it does not establish a cause for the 600-second failures. No host kernel or product verification policy is changed on that evidence. X86 resource selection and deadlines stay unchanged.

## Preallocated ARM test memory

The normal private anonymous-RAM fixture failed repeated preparation at four vCPUs/4 GiB and at one vCPU/4 GiB. Moving the optical controller did not remove the failure. A memfd-backed experiment instead exceeded the existing live-login deadline and was rejected. None of these tests changed host memory policies, the guest kernel or product verification.

Native pinned-QEMU diagnostic `496a57dc4e1f4583a13fefd3ff16d0fd` passed both complete root-helper refusals with private preallocated RAM: preparation took 18.978 and 4.853 host seconds, with the same four vCPUs, 4 GiB, ISO, closure manifest and product limits. The complete 16 GiB target comparison and no-attempt-marker check also passed, followed by clean shutdown. The [QEMU invocation manual](https://www.qemu.org/docs/master/system/invocation.html), consulted 2026-11-09, documents `memory-backend-ram` and `prealloc`; actual execution verifies these options on pinned QEMU 10.2.4.

Use `memory-backend-ram,id=kirios.ram,size=4096M,prealloc=on` as the ARM installed-scenario fixture's main RAM through `memory-backend=kirios.ram`. X86 arguments remain unchanged. Allocation is private to the disposable QEMU process, with no guest-memory file exported or host setting changed. Keep the original controller presentation, full disk comparisons and all existing stage/consent bounds. Require complete ARM install, detached boots, repair and interruption tests before accepting this fixture. This observed improvement does not establish a particular kernel, THP or hypervisor defect as the cause.
