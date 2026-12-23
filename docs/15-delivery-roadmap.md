# 15 · Milestones, tasks, gates and dependencies

Use these as a **sequential implementation backlog**. Do not begin a later milestone while the prior acceptance gate is failing. On every milestone, save evidence in `tests/reports/` and update the README.

## M0 · Foundation and evaluation

**Goal:** a working flake/configuration skeleton, not a fake distribution.

- [x] M0-01 Create flake outputs (`xps`, `thinkstation`, `arm-vm`, `vm-test`) and lockfile for NixOS 26.05/Home Manager 26.05.
- [x] M0-02 Add a minimal core module, generic VM hardware, users/hostname template, UEFI boot and network management.
- [x] M0-03 Create architecture gates for graphics/gaming/NVIDIA/certain kernels.
- [x] M0-04 Add flake evaluation and formatting checks in CI.
- [x] M0-05 Document host unknowns and ADRs; ensure no credentials/source paths in store.

**Gate:** `nix flake check` and host evaluation for both architectures; minimal x86_64 VM boots. Passed on 2026-11-07; see [M0 evidence](../tests/reports/2026-11-07-m0-foundation.md). M1 now has actual-ISO boot, fixed-VM installation and journal/failure/interruption evidence; Native fixed-VM ARM installation also passed M1-07 on 2026-11-09.

## M1 · Bootable network installer (first usable slice)

- [x] M1-01 Build x86_64 custom install ISO from stock NixOS installer module. [UEFI ISO boot evidence](../tests/reports/2026-11-07-m1-01-installer-iso.md); Secure Boot disabled; fixed-VM installation is separately evidenced by M1-05.
- [x] M1-02 Implement TUI wizard and no-write connectivity/hardware/disk preflight. [Actual-ISO acceptance](../tests/reports/2026-11-08-m1-02-acceptance.md) passed on 2026-11-08; physical Wi-Fi remains unqualified.
- [x] M1-03 Implement schema-validated install plan + preview + typed target erase confirmation. [Native/actual-ISO acceptance](../tests/reports/2026-11-08-m1-03-acceptance.md) passed on 2026-11-08; read-only scope, no write authorization.
- [x] M1-04 Implement one simple Disko GPT + ESP + Btrfs layout. [Native/actual-ISO acceptance](../tests/reports/2026-11-08-m1-04-acceptance.md) passed for the fixed disposable x86_64 VM fixture; optional LUKS remains M1a. OS installation/reboot is M1-05.
- [x] M1-05 Install pinned target closure and validated hardware configuration; boot into TTY. [Actual-ISO acceptance](../tests/reports/2026-11-08-m1-05-acceptance.md) passed for the fixed x86_64 VM, including runtime credentials, detached current/previous boots and rescue repair. [ADR 0014](adr/0014-offline-fixed-vm-installation.md) bounds the fixed by-id profile and UUID provenance instead of general generated hardware configuration.
- [x] M1-06 Test failure paths and emit redacted install journal. [Actual-ISO acceptance](../tests/reports/2026-11-08-m1-06-acceptance.md) passed for the fixed x86_64 VM: real failure/power cut, strict no-log-replay retrieval, independent identity checks and unchanged retry/sentinel hashes. [ADR 0015](adr/0015-install-journal-and-fail-closed-recovery.md) accepts diagnostic recovery and refusal of partial layouts; no resume command.
- [x] M1-07 Build ARM64 ISO and VM console installer after x86 flow works; do not rely on GPU. [Native acceptance](../tests/reports/2026-11-08-m1-07-acceptance.md) passed on 2026-11-09 for the fixed disposable ARM VM: offline installation, detached Limine boots, EFI repair, credentials and failure/power-cut checks, with full x86 regression. [ADR 0016](adr/0016-native-arm-fixed-vm-installer.md) records fixture and runner limits.

**Gate:** disposable UEFI x86_64 VM install->reboot, no credential leaks, wrong-disk guard tests; ARM64 ISO boot if test runner available.

## M2 · Functional Hyprland desktop

- [x] M2-01 UWSM Hyprland + Xwayland + portal + sound + clipboard + screenshot + lock/idle. [Native x86 UEFI VM acceptance](../tests/reports/2026-11-09-m2-01-acceptance.md) passes with virtio/llvmpipe, actual idle lock/PAM unlock and TTY recovery; both architectures evaluate. The integrated gate is separately recorded below.
- [x] M2-02 Basic greeter and fallback session, terminal/file manager/browser. [Native x86 UEFI acceptance](../tests/reports/2026-11-09-m2-02-acceptance.md) passes real password login, offline apps, compositor crash and independent TTY/password sudo recovery, plus reboot with persistent user files; both architectures evaluate. Fresh-ISO integration is now separately accepted below.
- [x] M2-03 Minimal Quickshell top bar and launcher; one session-bound user service. [Native x86 UEFI acceptance](../tests/reports/2026-11-09-m2-03-acceptance.md) passes offline keyboard/mouse app launching, lock/PAM unlock, shell stop/restart and logout/compositor-crash cleanup. Both architectures evaluate; fresh-ISO desktop integration remains pending.
- [x] M2-04 Shared theme tokens, mutable XDG preference store and live reload. [Native acceptance](../tests/reports/2026-11-10-m2-04-acceptance.md): actual appearance controls, safe corrupt fallback, shell restart/activation/UEFI reboot persistence, both-architecture evaluation and desktop regressions.
- [x] M2-05 Kiri Welcome with actual Skip/Finish, offline diagnostics, appearance navigation and separate persistent first-run state. [Native acceptance](../tests/reports/2026-11-11-m2-05-acceptance.md) passes both-architecture evaluation, actual UEFI reboot/activation persistence and all four desktop regressions. The fresh-ISO M2 gate is now separately accepted below.

**Gate:** fresh boot from ISO into usable session; preferences survive restart/rebuild; CLI/TTY recovery. Passed for the fixed disposable x86 KVM/UEFI MVP: [fresh-ISO acceptance](../tests/reports/2026-11-14-m2-desktop-iso.md) includes offline install, detached login, apps/audio, last-session/compositor/TTY recovery and actual current/previous-generation boots. Both-architecture evaluation and console safety regressions pass. Earlier M2-04/M2-05 evidence covers distinct integrated rebuild/activation persistence. General installation, physical hardware, ARM graphics and Secure Boot remain unqualified.

## M3 · Home Sync and restore

- [x] M3-01 Integrated Home Manager declarative package/dotfile defaults. Passed native x86 VM tests on 2026-11-19 ([report](../tests/reports/2026-11-19-m3-01-profile.md)); [ADR 0026](adr/0026-restricted-personal-profile.md) accepted.
- [x] M3-02 Git clone/fetch/status, dry-run and conflict-safe backup flow. Passed native x86 VM tests on 2026-12-23 ([report](../tests/reports/2026-12-23-m3-02-sync.md)); [ADR 0028](adr/0028-git-profile-sync.md) accepted.
- [x] M3-03 Per-host overlays and public/private user profile separation. Passed native x86 VM tests and both-architecture evaluation on 2026-12-23 ([report](../tests/reports/2026-12-23-m3-03-hosts-and-private-layer.md)); [ADR 0029](adr/0029-profile-hosts-and-private-layer.md) accepted.
- [x] M3-04 Optional age unlock with no plaintext store leakage. Passed native x86 VM tests and both-architecture evaluation on 2026-12-23 ([report](../tests/reports/2026-12-23-m3-04-encrypted-secrets.md)); [ADR 0030](adr/0030-encrypted-secrets-with-age.md) accepted.
- [ ] M3-05 Welcome integration; robust skip/offline handling.

**Gate:** two clean installations from same pinned commit match declared state; conflict tests preserve originals.

## M4 · `kirictl` CLI

- [ ] M4-01 Rust CLI skeleton, JSON envelope, error taxonomy and config schema.
- [ ] M4-02 `status`, `doctor`, `hardware probe`, `profile`, `theme`, `widgets` commands.
- [ ] M4-03 `apply --dry-run`, diff, privileged activation, rollback/generations.
- [ ] M4-04 `sync` commands and Welcome app backend integration.
- [ ] M4-05 Unit/integration tests, shell completion, man/help pages.

**Gate:** CLI modifies a profile via validated manifest, shows diff, applies, reports current generation, rolls back in VM.

## M5 · Performance engine and widget

- [ ] M5-01 Gather host capabilities and readings (CPU/RAM, battery, optional GPU/sensors).
- [ ] M5-02 Build policy state machine with precedence, notifications and timeout/revert behavior.
- [ ] M5-03 Bind safe power backend; avoid conflicting control services.
- [ ] M5-04 Expose read-only/status + narrow mode request API with authorization.
- [ ] M5-05 Quickshell compact/flyout/full Performance Center UI.
- [ ] M5-06 Benchmark polling overhead, unsupported ARM behavior, game exit/crash restore.

**Gate:** profile switches tested on laptop/workstation with UI/backend agreement, no privileged shell command injection.

## M6 · Gaming and compatibility

- [ ] M6-01 x86_64 Steam/Proton and Vulkan/32-bit graphics modules.
- [ ] M6-02 GameMode/MangoHud launch and exit validation.
- [ ] M6-03 Optional Gamescope console session with NVIDIA-specific tests and greeter fallback.
- [ ] M6-04 Node/NVM/VS Code/MCP smoke suite; nix-ld and explicit runtime wrappers.
- [ ] M6-05 Podman/Distrobox fallback; traditional SDK testing.

**Gate:** known compatible Proton game runs on physical supported GPU; GUI VS Code launches tested MCP Node subprocess.

## M7 · Physical hardware and performance polish

- [ ] M7-01 XPS host probing: GPU/Wi-Fi/battery/suspend/thermal, tune only measured regressions.
- [ ] M7-02 ThinkStation GPU identity, NVIDIA driver + 32-bit Vulkan, CUDA optional, Gamescope validation.
- [ ] M7-03 Stock-kernel performance baseline then controlled variants; record reproducible datasets.
- [ ] M7-04 ARM64 VM fallback graphics and boot/install evidence.
- [ ] M7-05 Accessibility, robustness, long-run tests, local backup drills.

**Gate:** hardware matrix signed off; no blocking regressions versus stock baseline.

## M8 · Publishing and long-term maintenance

- [ ] M8-01 Signed release metadata, ISO checksum/signature and versioning.
- [ ] M8-02 x86_64 and aarch64 CI release builds with reproducibility evidence.
- [ ] M8-03 Optional x86 builder/cache on ThinkStation; ARM builder on macOS Linux VM.
- [ ] M8-04 Updates UI, changelog, generation protection and safe cleanup policy.
- [ ] M8-05 End-user recovery docs, non-goals and unsupported-game/hardware disclosures.

**Gate:** a fresh user can verify ISO, install, restore optional home, run diagnostics and recover previous generation.

## Critical path

`M0 -> M1 -> M2 -> M3 -> M4 -> M5 -> M6 -> M7 -> M8`.

Small user-facing additions can happen in parallel **after M2**; do not build complex QML dashboards before installer, desktop session and state model are functional. A bounded optional Phase M1a for LUKS can complete after first unencrypted install test.

Visual specifications can begin alongside M2-05 without changing that implementation order. The [desktop design plan](implementation/desktop-design.md) schedules direction/component/motion work first, one animated prototype after the M2 gate, incremental widgets afterward, and Performance Center integration in M5.

## Definition of complete per ticket

Code reviewed, tests green in actual target environment, docs updated, rollback/error path explained, and hardware caveats captured. No “works on my terminal” acceptance for VS Code/GUI/MCP integration.
