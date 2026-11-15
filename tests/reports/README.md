# Validation Reports

Store small, sanitized evidence reports here. A report records an observation, not an intention. Planned commands belong in [the validation guide](../../docs/implementation/validation.md).

Use `YYYY-MM-DD-milestone-or-topic.md` filenames. Include:

- Milestone/ticket and status: passed, failed, blocked or not run.
- Git revision, lockfile digest/input revisions, build and test host architecture/OS, tool/firmware versions.
- Exact commands, exit codes and observations; distinguish evaluation, build, ISO boot, install, reboot and desktop results.
- Artifact paths/hashes and sanitized log/screenshot locations. Keep large artifacts outside Git.
- Negative/safety tests, real versus mock providers and security implications.
- Failures, unrun checks, hardware unknowns and next ticket.

Never commit credentials, passwords/hashes, private keys, personal diagnostic dumps, VM disks, ISO files or full unreviewed logs. Public cache verification keys may be recorded explicitly as reviewed trust evidence. Reports must describe the limits of rollback and data recovery where relevant.

## Report Index

| Report | Scope |
|---|---|
| [2026-11-07 planning](2026-11-07-planning.md) | Specification review, environment observations and documentation validation; no implementation gate passed |
| [2026-11-07 Linux readiness](2026-11-07-linux-readiness.md) | SSH, resources, Documents checkout, Nix daemon and diskless nested KVM verified |
| [2026-11-07 remote workflow](2026-11-07-remote-workflow.md) | Mac-source/Linux-job workflow, transfer/recovery guards and tiny native Nix build; historical evidence from before M0 resumed |
| [2026-11-07 M1-01 installer ISO](2026-11-07-m1-01-installer-iso.md) | Actual x86_64 UEFI ISO boot, local diagnostics/network, source metadata and poweroff; guarded installation and Secure Boot pending |
| [2026-11-07 M0 foundation](2026-11-07-m0-foundation.md) | Locked inputs, both-architecture evaluation and guards, native checks, real x86 Limine UEFI boot/reboot/network; installer and desktop pending |
| [2026-11-07 M1-02 preflight](2026-11-07-m1-02-preflight.md) | Historical partial read-only Rust/contract and disk-hash evidence; first online failure and LTS pause, followed by November 8 acceptance |
| [2026-11-07 LTS evaluation](2026-11-07-lts-evaluation.md) | Provider research, immutable Cyberus evaluation on both architectures and guest trust inspection; no production migration or candidate build/boot acceptance |
| [2026-11-08 preflight diagnostics](2026-11-08-preflight-diagnostics.md) | Historical failed online run retains per-check JSON and shutdown disk hashes; source HTTPS isolated before the later fix and acceptance |
| [2026-11-08 M1-02 acceptance](2026-11-08-m1-02-acceptance.md) | Stable maintenance policy adopted; source fingerprint fix, native checks and actual UEFI ISO online/offline no-write acceptance passed |
| [2026-11-08 M1-03 plan review](2026-11-08-m1-03-plan-review.md) | Historical portable checkpoint and SSH-agent signing block, followed by native/actual-ISO acceptance |
| [2026-11-08 M1-03 acceptance](2026-11-08-m1-03-acceptance.md) | Native checks, both-architecture evaluation and actual UEFI ISO plan/consent failure cases passed; complete disposable-disk hashes unchanged |
| [2026-11-08 M1-04 VM layout](2026-11-08-m1-04-acceptance.md) | Native and actual-ISO fixed-VM Disko layout/refusal tests pass; negative target and sentinel hashes unchanged |
| [2026-11-08 M1-05 installation](2026-11-08-m1-05-acceptance.md) | Native checks, both-architecture evaluation, offline fixed-VM install, detached current/previous boots, runtime credential checks and rescue repair pass; sentinel unchanged |
| [2026-11-08 M1-06 journal](2026-11-08-m1-06-acceptance.md) | Bounded redacted journals, actual stage failure/power cut, strict no-log-replay diagnostic retrieval and partial-disk refusal pass; full normal install/boot/repair regression and sentinel checks pass |
| [2026-11-08 installer UI](2026-11-08-installer-ui.md) | Real VGA screenshots of Kiri Setup and NetworkManager from the accepted ISO; clean source NAR identity and diskless shutdown verified |
| [2026-11-08 M1-07 preparation](2026-11-08-m1-07-preparation.md) | ARM architecture/help/write gates and native diskless UEFI test prepared; x86 regression evidence recorded separately, ARM build/boot/install unrun |
| [2026-11-09 M1-07 acceptance](2026-11-08-m1-07-acceptance.md) | Native ARM ISO, offline fixed-VM install, detached Limine boots/repair, credential audits, failure/power-cut diagnosis and full x86 regression passed; graphics and Secure Boot remain unqualified |
| [2026-11-09 M2-01 desktop](2026-11-09-m2-01-acceptance.md) | Opt-in UWSM/Hyprland session; real x86 UEFI virtio/llvmpipe rendering, Xwayland/clipboard/portals/virtual audio, idle lock/PAM unlock and TTY recovery passed; both architectures evaluate, M1 closures unchanged; actual screenshots included |
| [2026-11-09 M2-02 greeter/apps](2026-11-09-m2-02-acceptance.md) | Password text greeter, offline Foot/Thunar/Firefox, actual compositor crash and independent TTY/password sudo recovery, UEFI reboot and persistent user files pass; manual session/idle regression and both-architecture evaluation pass, M1 closures unchanged; actual screenshots and UI follow-ups included |
| [2026-11-10 M2-03 Kiri Shell](2026-11-09-m2-03-acceptance.md) | Packaged background/panel, offline keyboard/mouse launcher, lock/PAM unlock, bounded shell recovery and session cleanup; both-architecture evaluation and desktop/login regressions; actual screenshots and remaining Firefox/audio observations |
| [2026-11-10 M2-04 preferences](2026-11-10-m2-04-acceptance.md) | Shared tokens, live appearance controls, strict atomic user preferences, corrupt fallback and restart/activation/UEFI reboot persistence; both-architecture evaluation, desktop regressions and original screenshots |
| [2026-11-11 M2-05 Welcome](2026-11-11-m2-05-acceptance.md) | Offline first use, actual Skip/Finish, typed read-only local diagnostics, separate create-only receipt, restart/activation/UEFI reboot persistence and four desktop regressions |
| [2026-11-14 fresh-ISO desktop](2026-11-14-m2-desktop-iso.md) | Fixed-VM MVP passed: actual offline desktop install, detached password login, apps/audio, session/TTY/reboot/previous-generation recovery, console safety regressions and both-architecture evaluation; original screenshots included |
