# Ordered Implementation Backlog

Date: 2026-11-15. M0 and M1-01 through M1-07 passed for the fixed disposable VM fixtures. Native ARM64 console installation, installed boots/repair and failure/interruption qualification now pass, with complete x86 regression. M2-01/M2-02 now also pass native x86 desktop, password greeter, offline apps and session/TTY/reboot recovery. M2-03 now passes native x86 Kiri Shell rendering, offline launcher, lock and session/service recovery. M2-04 now passes shared tokens, mutable preferences, live reload and exact-byte persistence. M2-05 now passes offline Welcome, local diagnostics and first-use persistence. The fresh-ISO M2 gate now passes for the fixed x86 VM MVP. M3-01 passed on 2026-11-19 and M3-02, M3-03 and M3-04 on 2026-12-23; M3-05 onward are not started. IDs refer to [the original roadmap](../15-delivery-roadmap.md); substeps below elaborate those tickets. Check an item only after its acceptance evidence is linked from a report.

## Next: M3-05 Welcome integration

M3-04 passed on 2026-12-23: a profile can carry age-encrypted secrets, which
`kirictl secrets unlock` decrypts into memory for one login
([report](../../tests/reports/2026-12-23-m3-04-encrypted-secrets.md), [runbook](secrets.md)).
[ADR 0030](../adr/0030-encrypted-secrets-with-age.md) is proposed.

M3-03 passed on 2026-12-23: a profile can hold settings for named machines, and
a private repository can be laid over a shared one
([report](../../tests/reports/2026-12-23-m3-03-hosts-and-private-layer.md)).
[ADR 0029](../adr/0029-profile-hosts-and-private-layer.md) is accepted.

M3-02 passed on 2026-12-23: `kirictl sync` fetches a profile repository,
previews it, backs up conflicting files and writes a stage
([report](../../tests/reports/2026-12-23-m3-02-sync.md), [runbook](sync.md)).
[ADR 0028](../adr/0028-git-profile-sync.md) is accepted. Applying a profile
stays in M4-03.

M3-01 passed on 2026-11-19: the restricted manifest, `kirictl profile` and the
Home Manager adapter pass evaluation, Rust, contract and native x86 VM tests
([report](../../tests/reports/2026-11-19-m3-01-profile.md),
[runbook](profile.md)), and [ADR 0026](../adr/0026-restricted-personal-profile.md)
is accepted.

## Earlier: desktop and M2

Desktop update, 2026-11-19: the Quiet and Studio experiences are built
([experience report](../../tests/reports/2026-11-16-desktop-experience.md)) and the
fresh-ISO desktop install passes again on that source
([regression run](../../tests/reports/2026-11-19-desktop-iso-regression.md)).
The experience choice is saved since 2026-12-22
([report](../../tests/reports/2026-12-22-saved-experience.md)). Open desktop items:
the Performance Center (M5 backend) and a calendar source for Today.

[Fresh-ISO desktop acceptance](../../tests/reports/2026-11-14-m2-desktop-iso.md) now passes actual offline installation, detached desktop/audio/session/TTY/reboot/previous-generation recovery, both-architecture checks and console safety regressions. The [completed plan](desktop-iso.md) and [ADR 0023](../adr/0023-fixed-desktop-installation-media.md) preserve the separate console profiles.

Visual direction selection and one measured animation prototype can proceed under the [desktop design plan](desktop-design.md); broader widgets remain staged.

The user accepted [ADR 0011](../adr/0011-supported-stable-release-maintenance.md): retain pinned upstream NixOS 26.05, maintain updates and qualify successor stable releases before support expires. No vendor migration is planned. M1-02 source HTTPS was corrected and actual-ISO acceptance passed. M1-03 native validation and actual-ISO consent/failure/no-write acceptance passed. M1-04 passed [native and actual-ISO layout acceptance](../../tests/reports/2026-11-08-m1-04-acceptance.md); physical/general targets stay disabled. [The maintenance policy](maintenance-model.md) replaces the prior provider-selection prerequisite.

Native [M1-07 acceptance](../../tests/reports/2026-11-08-m1-07-acceptance.md) passed under ADR 0016. M2-01 and [M2-02 acceptance](../../tests/reports/2026-11-09-m2-02-acceptance.md) qualify the opt-in native x86 virtio/llvmpipe desktop, password greeter, offline apps and real session/TTY/reboot recovery. [M2-03 acceptance](../../tests/reports/2026-11-09-m2-03-acceptance.md) now qualifies the minimal Kiri Shell background, top bar, keyboard/mouse launcher, lock and real stop/crash/logout recovery. [M2-04 acceptance](../../tests/reports/2026-11-10-m2-04-acceptance.md) now qualifies shared tokens, strict user-owned preferences, six live controls, corrupt fallback and exact-byte persistence through shell restart, distinct integrated activation and actual UEFI reboot. [M2-05 acceptance](../../tests/reports/2026-11-11-m2-05-acceptance.md) now qualifies offline Welcome, actual Skip/Finish, local diagnostics and separate create-only dismissal state through restart/activation/UEFI reboot. The integrated desktop gate now passes while preserving separate runtime-state ownership. Firefox's extra offline tab and PipeWire's X11 bell teardown crash were reproduced, corrected through upstream settings and verified in rebuilt media. The watchdog advisory remains audited. ARM graphics readiness remains a separate gate.

## M0: Foundation

Prerequisite: [Linux host readiness](README.md) recorded. No physical disk access is needed.

M0-01 through M0-05 passed; evidence and limitations are recorded in the
[M0 report](../../tests/reports/2026-11-07-m0-foundation.md). CI definitions are
implemented and locally checked; M0 did not claim a GitHub run or ARM runtime.
Native ARM evidence is tracked independently in M1-07.

- [x] M0-01: Inspect local instructions and tree, initialize local Git tracking if absent, and add narrowly scoped ignores for build/VM artifacts. Verify the specified release branches, compatible Home Manager and Disko commits; create `flake.nix` and a real `flake.lock`. Document input sources, licenses and update policy.
- [x] M0-02: Implement `modules/core/`, minimal VM hardware and `hosts/{vm-test,arm-vm,xps,thinkstation}` composition. Verify the user-selected Limine integration against locked upstream NixOS sources and both architectures; provide Limine UEFI boot, network, safe local user setup and recovery console. See [ADR 0008](../adr/0008-limine-bootloader.md). Physical hosts remain explicitly unqualified templates; no guessed UUIDs or GPU IDs.
- [x] M0-03: Add architecture/capability assertions. Test that gaming and proprietary vendor selections fail safely on ARM and are disabled by default for unknown hardware. Keep the stock kernel baseline.
- [x] M0-04: Add dev shells, pinned formatting/check tooling and native Linux CI. Evaluate all host outputs, build the current architecture's checks, and create an x86_64 QEMU/UEFI VM boot check. Do not enable privileged tests on untrusted contributions without isolation.
- [x] M0-05: Record configuration ownership, unresolved hardware, security review and evidence. Verify that public sources, generated configuration and logs contain no credentials or local private source paths. Save a boot/network report.

Planned paths: `flake.nix`, `flake.lock`, `modules/core/`, `modules/hardware/`, `hosts/`, `tests/eval/`, `tests/vm/`, `.github/workflows/`. Add Home Manager to the module graph here; user-program and desktop defaults arrive in M2.

Gate: all named hosts evaluate, relevant native checks pass, and a minimal x86_64 guest boots via UEFI and has network. A successful Nix evaluation alone is insufficient. M0 passed; M1-01 now also has ISO boot evidence.

## M1: Guarded Network Installer

- [x] M1-01: Build an x86_64 ISO from the locked upstream installation module. Package network/clock diagnostics, rescue console, installer and source metadata. Boot the actual ISO under UEFI before implementing writes. [Passed evidence](../../tests/reports/2026-11-07-m1-01-installer-iso.md); upstream rescue installer only, Kiri Setup begins in M1-02.
- [x] M1-02: Implement no-write probe/preflight and minimal Kiri Setup TUI. Cover wired networking, runtime Wi-Fi credentials, clock/DNS/TLS, source/cache access and safe disk enumeration. Implement the small read-only `kirictl hardware probe` subset needed for diagnostics using the same typed probe model.

  Passed with eleven Rust tests, eight native workflow tests, both-architecture evaluation and actual UEFI ISO online/offline preflight. Complete disposable-disk hashes stayed unchanged. See [acceptance](../../tests/reports/2026-11-08-m1-02-acceptance.md) and [runbook](preflight.md); physical Wi-Fi remains unqualified.

- [x] M1-03: Harden and test `InstallPlan` and confirmation protocol before the executor. Add valid/invalid fixtures; define source/hash validation, field constraints, architecture/feature rules and a fresh disk observation. Bind consent to immutable plan content. Freeze the fixture/schema relationship before UI integration.

  Read-only implementation and 38 shared fixtures are accepted under [ADR 0012](../adr/0012-install-plan-and-consent.md). Native Rust/CLI/schema/workflow/format checks, both-architecture evaluation and actual-ISO consent/failure tests pass. Complete target/sentinel hashes are unchanged. See [acceptance evidence](../../tests/reports/2026-11-08-m1-03-acceptance.md) and [the runbook](install-plan.md).
- [x] M1-04: Implement one reviewed GPT + ESP + unencrypted Btrfs layout through pinned Disko. First dry-run the operation preview, then test only inside a disposable VM. Exclude installer/live media, mounted/in-use devices and ambiguous targets. Repeat identity checks after typed confirmation immediately before writes.

  [Accepted evidence](../../tests/reports/2026-11-08-m1-04-acceptance.md): fixed 16 GiB QEMU target only; GPT, 1 GiB FAT32 ESP and Btrfs subvolumes verified, all refusal cases pass, negative target and sentinel hashes unchanged. [ADR 0013](../adr/0013-disposable-vm-layout-executor.md) documents the script preview, private helper/lock, one-attempt marker and remaining hotplug/recovery limits. No OS is installed.

- [x] M1-05 (accepted for the fixed VM; [runbook](vm-installation.md), [ADR 0014](../adr/0014-offline-fixed-vm-installation.md)): Build/fetch the pinned target before destruction where feasible, install generated and validated target/hardware configuration, set account credentials through protected runtime input, install Limine and save non-secret source metadata. Verify closure/mount/ESP state, then offer reboot. Prove ISO-detached boot, current/previous generation boot and rescue repair. Never encode passwords/hashes as Nix strings.

  [Native/actual-ISO acceptance](../../tests/reports/2026-11-08-m1-05-acceptance.md) passed: prebuilt current/recovery closures, fixed by-id hardware profile and observed UUID provenance, hidden runtime credentials, offline installation, detached password login/sudo, NAT/offline boots, previous generation and rescue repair. ADR 0014 documents the fixed profile instead of general generated hardware config. There is no durable resume or general wizard.

- [x] M1-06 (accepted for the fixed VM; [runbook](install-journal.md), [ADR 0015](../adr/0015-install-journal-and-fail-closed-recovery.md)): Add redacted stage journal and error recovery. Test wrong confirmation, replaced disk/plan, network loss, corrupt source, executor interruption and failed installation. Never retry formatting automatically; post-format resume must independently verify disk/filesystem identity, mounts and source revision. The accepted policy is diagnostic retrieval and refusal of partial layouts; no resume command is exposed.

  [Native/actual-ISO acceptance](../../tests/reports/2026-11-08-m1-06-acceptance.md) passed: bounded redacted records, malformed journal/corrupt closure refusal, real stage failure, abrupt QEMU cut, strict no-log-replay retrieval, identity checks, retry refusals and unchanged full target/sentinel comparisons. The final run also repeats normal installation, credential audits, current/previous boot and EFI repair. The historical preparation failure was reproduced during M1-07 as reversed virtual-disk discovery; ADR 0016 records the target-first harness correction and regression evidence.
- [x] M1-07: After x86 passes, build the ARM ISO on native ARM64 Linux and test UEFI console install/reboot. If unavailable, preserve the output/evaluation work and explicitly mark build/boot tests not run.

  [M1-07 acceptance](../../tests/reports/2026-11-08-m1-07-acceptance.md) passed on 2026-11-09: native ISO construction, actual rescue/preflight/plan/format, offline guarded installation, ISO-detached current/offline/previous boots with real password login/sudo, EFI repair/repaired boot, credential audits, actual stage failure and durable power-cut diagnosis. Whole negative target and sentinel comparisons match. The same product/configuration source passed complete x86 regression. See [the ARM runbook](arm-installer.md), ADR 0016 and [historical preparation](../../tests/reports/2026-11-08-m1-07-preparation.md). Physical/general ARM hardware, desktop and Secure Boot remain unqualified.

Planned paths: `installer/{iso,tui,executor,profiles}/`, `contracts/`, `tools/kirictl/`, `tests/{unit,integration,vm}/`. The executor is an internal component, not a second public management CLI. Do not implement the illustrative `project-install` command names as a new public interface.

Gate: boot the built ISO, complete a confirmed install into a virtual target disk, remove the ISO, boot the installed system, log in and verify network/offline reboot. Record disk-guard failures and redaction checks. The subsequent fresh-ISO M2 desktop gate is accepted below.

### Contract Work Required Before M1 Writes

| Gap in supplied examples | Required resolution |
|---|---|
| Model/serial are optional; no major:minor field | Specify required executor observations separately from portable plan data; fail closed when identity cannot be established. Give test disks stable virtual serials. A by-id string alone is not consent. |
| Revision/hash constraints check length only | Define canonical full source revision and lock-content digest formats, validate actual values, and tie installed content to the reviewed source. |
| Schema permits unsafe combinations | Add semantic validation for host/arch, supported features, disk usage/size, locale/timezone, username and hostname. Syntax validation does not replace capability or device checks. |
| No binding between preview and execution | Freeze/revalidate the plan and retain a fingerprint plus fresh disk observation. Reject changes after review; no reusable consent token for altered plans. |
| Trust bootstrap not specified | Use a trusted source revision/hash embedded in the development ISO initially. Reject invalid signed manifests if supplied; do not require production signing keys to test a locally pinned development ISO. Define signed release metadata before publication. |
| Dry-run could accidentally invoke Disko | Specify no-write guarantees and test host-side virtual-image hashes plus guest device observations. Preflight may access network/store but must not write the target. |
| Executor privilege boundary is only prose | Define allowed requests/arguments, caller authorization, exclusive execution, restricted paths and redacted logging. Ensure no arbitrary file/shell operation is accepted. |

Record material schema/protocol decisions as ADRs and update affected contracts together. [ADR 0012](../adr/0012-install-plan-and-consent.md) implements the v2 plan/source/review subset explicitly, with native and actual-ISO read-only acceptance. The [M1-04 runbook](vm-layout.md) and [ADR 0013](../adr/0013-disposable-vm-layout-executor.md) define the separate fixed-VM write boundary. Disko dry-run prints a script path; show the exact generated script rather than claiming a computed diff. Physical/general disk writes and recovery remain unqualified.

### M1a: Encryption Follow-Up

- [ ] After the unencrypted gate, add LUKS2 using runtime key input and the locked initrd options. Cover unlock, wrong key, reboot and recovery in a VM; inspect logs/store for leakage.
- [ ] Document recovery-key handling and what generations/snapshots do not restore. Keep encryption unavailable in the UI until the path passes.

M1a may follow M1 acceptance without delaying the initial unencrypted VM experiment; it is required before claiming encrypted-install support.

## M2: Desktop MVP

- [x] M2-01: Add UWSM/Hyprland, Xwayland, portals, audio, clipboard, screenshots and lock/idle, verifying option names against the lock. Avoid duplicate session management. [Native x86 UEFI acceptance](../../tests/reports/2026-11-09-m2-01-acceptance.md) passes real virtio/llvmpipe rendering, application/portal/audio checks, five-minute idle lock, PAM unlock and TTY recovery; both architectures evaluate. Opt-in module only; M1 targets remain console-only.
- [x] M2-02: Add greeter, terminal, file manager/browser and a reliable TTY/session fallback. [Native x86 UEFI acceptance](../../tests/reports/2026-11-09-m2-02-acceptance.md) passes named-session password login, offline Foot/Thunar/Firefox use, exact compositor-PID crash recovery, independent TTY/password sudo recovery and UEFI reboot with persistent user files. Both architectures evaluate; M1 installed-system closures remain identical. This ticket's original fixture is opt-in; fresh-ISO desktop integration is now separately accepted below.
- [x] M2-03: Package minimal Kiri Shell top bar and launcher with one session-bound user service and locally licensed background. [Native x86 UEFI acceptance](../../tests/reports/2026-11-09-m2-03-acceptance.md) passes keyboard/mouse launching, lock/PAM unlock, explicit stop/start, shell SIGKILL/restart and logout/compositor-crash cleanup. Both architectures evaluate; M1 closures remain identical. The watchdog advisory is audited; remaining Firefox/audio observations are documented, not hidden.
- [x] M2-04: Shared tokens, strict v1 mutable preferences, unprivileged atomic updates, corrupt/future-file preservation and live appearance controls. [M2-04 acceptance](../../tests/reports/2026-11-10-m2-04-acceptance.md) passes native mouse/CLI/reload tests, exact-byte persistence through shell restart, distinct offline NixOS/Home Manager activation and actual UEFI reboot/password login; both architectures evaluate, all three desktop regressions pass and M1 installed-system paths remain identical. [Runbook](preferences.md), [ADR 0020](../adr/0020-runtime-preferences-and-theme-tokens.md).
- [x] M2-05: Minimal Kiri Welcome with actual Skip/Finish, offline local diagnostics, appearance navigation and manual reopening. Separate create-only state survives shell restart, distinct activation and actual UEFI reboot. Read-only `kirictl status`/`doctor` preserve shared JSON/errors, explicit unavailable observations and no-fix behavior. [M2-05 acceptance](../../tests/reports/2026-11-11-m2-05-acceptance.md) passes both-architecture evaluation and all four desktop regressions; the fresh-ISO gate is now separately accepted below.

Planned paths: `modules/desktop/`, `home/{common,desktop}/`, `desktop/{hyprland,quickshell,theme}/`, `tools/kirictl/`, `tests/vm/`.

- [x] Integrated M2 gate: [fresh-ISO acceptance](../../tests/reports/2026-11-14-m2-desktop-iso.md) passes actual offline install, detached password desktop, Welcome/diagnostics, app use, virtual audio after logout/compositor failure, TTY recovery, cold reboot and previous-generation persistence. Firefox and PipeWire follow-ups are corrected and retested. Both architectures evaluate; console safety regressions pass and M1 installed paths are unchanged.

Gate passed for the fixed disposable x86 KVM/UEFI VM MVP. General installation, physical hardware/audio, encryption, ARM graphics and Secure Boot remain unqualified. Foot's deprecated color-section warning and Hyprland's update notice are recorded polish work.

## Later Milestones

The [desktop visual and motion plan](desktop-design.md) begins design specifications alongside M2-05. Complex animated widget implementation follows the fresh-ISO M2 gate; the Performance Center remains tied to M5. Current shell styling stays replaceable until a visual direction is selected.

Detailed contracts should be refined at each milestone boundary after prior gates pass. Do not begin these subsystems during M0-M2.

| Stage / original tickets | Implementation focus | Required evidence |
|---|---|---|
| M3-01..05 | Extend existing integrated HM with restricted manifest/adapter, private Git credentials, conflict-preserving backups, host overlays and optional age/SOPS | Hostile-path tests, no arbitrary Nix/hooks, identical declared state on two installs, original-byte preservation and no secret leaks |
| M4-01..05 | Expand early Rust CLI into full management, preserving JSON/exit codes; validated intents, diff/apply, authorization, serialized activation, generations and rollback | Contract tests plus actual VM activation/failure/rollback and previous-generation boot |
| M5-01..06 | Capability probes, nullable telemetry, policy precedence, reversible upstream mode requests and Performance Center | Mock/real labels, permission denial, missing sensors, service/game crash restoration and measured polling overhead |
| M6-01..05 | x86 GPU-gated Steam/Vulkan/GameMode, optional Gamescope; stable/project/compatibility developer runtimes | Real compatible Proton title and driver details; GUI-launched VS Code/MCP Node fixture, NVM, Python/Cargo/container smoke |
| M7-01..05 | Exact hardware configuration, suspend/devices, ARM graphics tier, stock baseline and optional reversible experiments | Physical host matrix, backup/recovery drills, repeatable measurements and documented regressions |
| M8-01..05 | Signed artifacts/metadata, native release CI, optional builders/cache, updates/retention and recovery docs | Verified release install/restore/rollback, support status, signing custody and published limitations |

## Updating Status

For every completed ticket, add the report path beside its checkbox and update [the handoff](README.md). Keep failed or unrun checks explicit. Update the original roadmap's matching item only when its scope is fulfilled; early subsets of M4 do not complete M4 tickets. Keep hardware facts and design changes in [the decision register](decisions-and-risks.md) and ADRs.
