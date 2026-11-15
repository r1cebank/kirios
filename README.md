# KiriOS: Agent Build Pack

**Status:** M0 and M1-01 through M1-07 passed for the fixed disposable x86_64 and ARM64 console-installer VMs. The fresh-ISO x86 desktop VM MVP passes installation, detached login, apps/audio and recovery; general hardware installation remains pending.<br>
**Baseline:** Pinned upstream NixOS 26.05 with tested upgrades across supported stable releases.<br>
**Initial specification:** 2026-10-12.  
**KiriOS branding revision:** 2026-10-13.  
**Project name:** **KiriOS** (canonical); **namespace:** `kirios`; **management CLI:** `kirictl`.  
**Target architectures:** `x86_64-linux` (Dell XPS, ThinkStation) and `aarch64-linux` (macOS-hosted Linux VM).
**Public repository:** [r1cebank/kirios](https://github.com/r1cebank/kirios).

## Implementation planning

As of **2026-11-15**, the Mac-agent/Linux-execution workflow, M0 foundation and M1-01 ISO boot have passed their recorded gates. M1-02 passed actual UEFI ISO online/offline preflight and unchanged disposable-disk hash checks; it provides read-only diagnostics and Kiri Setup. The user accepted maintaining KiriOS across supported upstream stable releases; the existing input pins remain, with no vendor migration. See [ADR 0011](docs/adr/0011-supported-stable-release-maintenance.md). M1-03 passed native checks and actual-ISO read-only plan validation/consent tests, with unchanged disposable-disk hashes. M1-04 passed [native and actual-ISO acceptance](tests/reports/2026-11-08-m1-04-acceptance.md) for the fixed disposable-VM Disko formatter, including layout, refusal cases and unchanged sentinel hashes. M1-05 passed [offline installation and installed Limine acceptance](tests/reports/2026-11-08-m1-05-acceptance.md), including ISO-detached current/previous generation boots, protected credentials and rescue repair. M1-06 passed [redacted journal and failure/interruption acceptance](tests/reports/2026-11-08-m1-06-acceptance.md), including strict no-log-replay retrieval and refusal of partial layouts. No resume command is exposed. [M1-07 native ARM acceptance](tests/reports/2026-11-08-m1-07-acceptance.md) passed fixed-VM offline console installation, detached Limine boots, EFI repair and failure/interruption checks, with full x86 regression. [M2-01 desktop acceptance](tests/reports/2026-11-09-m2-01-acceptance.md) passed native x86 UEFI virtio/llvmpipe rendering, UWSM session ownership, application/portal/virtual-audio checks, idle lock/PAM unlock and TTY recovery. Both architectures evaluate; the accepted M1 installed-system closures remain identical. [M2-02 greeter/apps acceptance](tests/reports/2026-11-09-m2-02-acceptance.md) passed password login, offline Foot/Thunar/Firefox use, compositor crash recovery, independent TTY/password sudo recovery and UEFI reboot with persistent user files.

[M2-03 Kiri Shell acceptance](tests/reports/2026-11-09-m2-03-acceptance.md) passed its packaged background, top bar, offline keyboard/mouse launcher, lock/PAM unlock and shell/session recovery. Both architectures evaluate, desktop/login regressions pass and M1 closures remain identical. [M2-04 preferences acceptance](tests/reports/2026-11-10-m2-04-acceptance.md) now passes shared theme tokens, atomic user-owned preferences, live appearance controls and exact-byte persistence through shell restart, integrated activation and actual UEFI reboot. Both architectures evaluate and all desktop regressions pass. [M2-05 Welcome/diagnostics](tests/reports/2026-11-11-m2-05-acceptance.md) now passes offline first use, actual Skip/Finish, read-only status/doctor and dismissal persistence through restart, activation and UEFI reboot. [Fresh-ISO M2 integration](tests/reports/2026-11-14-m2-desktop-iso.md) now passes actual offline installation, detached desktop, clean audio/session recovery, TTY and previous-generation boot, with console safety regressions and both-architecture evaluation. The fixed-VM MVP is accepted. Next is the restricted M3 personal-profile contract; visual direction selection and a measured animation prototype can proceed alongside it.

- [Planning index and Linux handoff](docs/implementation/README.md)
- [Mac agent and remote Linux workflow](docs/implementation/development-workflow.md)
- [M0 foundation operations](docs/implementation/foundation.md)
- [Development ISO and Secure Boot policy](docs/implementation/installer-iso.md)
- [M1-01 ISO boot evidence](tests/reports/2026-11-07-m1-01-installer-iso.md)
- [Read-only preflight implementation](docs/implementation/preflight.md) and [M1-02 acceptance evidence](tests/reports/2026-11-08-m1-02-acceptance.md)
- [InstallPlan/consent contract](docs/implementation/install-plan.md) and [M1-03 acceptance evidence](tests/reports/2026-11-08-m1-03-acceptance.md)
- [VM layout executor](docs/implementation/vm-layout.md), [current UI/capture](docs/implementation/ui-capture.md) and [real screenshots](tests/reports/2026-11-08-installer-ui.md)
- [Fixed VM installation](docs/implementation/vm-installation.md) and [M1-05 acceptance](tests/reports/2026-11-08-m1-05-acceptance.md)
- [ARM installer qualification and runner handoff](docs/implementation/arm-installer.md)
- [Fresh-ISO desktop integration plan](docs/implementation/desktop-iso.md)
- [Kiri Shell packaging and recovery](docs/implementation/kiri-shell.md) and [M2-03 acceptance/screenshots](tests/reports/2026-11-09-m2-03-acceptance.md)
- [Install journal and partial-disk diagnosis](docs/implementation/install-journal.md) and [M1-06 acceptance](tests/reports/2026-11-08-m1-06-acceptance.md)
- [Supported stable maintenance policy](docs/implementation/maintenance-model.md) and [historical LTS research](docs/implementation/lts-evaluation.md)
- [Locked sources and update policy](docs/implementation/sources-and-updates.md)
- [M0 acceptance evidence](tests/reports/2026-11-07-m0-foundation.md)
- [Implementation plan](docs/implementation/plan.md)
- [Ordered backlog](docs/implementation/backlog.md)
- [Validation and evidence](docs/implementation/validation.md)
- [Decisions, risks, and deferred questions](docs/implementation/decisions-and-risks.md)
- [Planning baseline report](tests/reports/2026-11-07-planning.md)

The numbered specifications below remain the product baseline. The planning documents translate them into executable work; [ADR 0007](docs/adr/0007-delivery-boundaries-and-early-cli.md) records the MVP boundary and early CLI dependencies. `MANIFEST.json` is the original specification-pack inventory, not a live inventory of this evolving workspace.

## Project identity

**KiriOS** is the operating system and distribution brand. Its internal identifier is `kirios` (lowercase). Components are **Kiri Setup**, **Kiri Desktop**, **Kiri Shell**, **Kiri Welcome**, **Kiri Sync**, and **Kiri Performance Center**. The sole project management CLI is `kirictl`. See [`docs/19-brand-and-naming.md`](docs/19-brand-and-naming.md).

## Mission

Build a reproducible, approachable NixOS distribution with a fast **network-assisted ISO installation**, first-boot **home/environment sync**, polished **Hyprland + Quickshell** desktop, **kirictl** management CLI, safe **Performance Center** widget, and optional **Steam/Proton/Gamescope gaming session**. Optimize *measured performance and efficiency*, not benchmark theater.

The repository contains specifications, contracts, an implementation backlog, a pinned foundation and VM tests. Its development ISO includes the Kiri Setup diagnostics menu, `kirictl hardware probe` and an explicit experimental formatter for one fixed disposable VM fixture. A separate command installs a pinned system offline onto that fixed blank VM disk and provisions runtime credentials. Root-only durable checkpoints and fail-closed partial-disk diagnosis are accepted for that fixture. The opt-in desktop module provides tested UWSM/Hyprland, a password text greeter, Firefox and Thunar; see the [desktop runbook](docs/implementation/desktop.md) and [actual screenshots](tests/reports/2026-11-09-m2-03-acceptance.md). The [Kiri Shell runbook](docs/implementation/kiri-shell.md) describes the tested panel and launcher. The [runtime preference runbook](docs/implementation/preferences.md) describes the implemented appearance controls and unprivileged CLI. General installation, post-format resume, production signing keys and other management commands remain unimplemented. Secure Boot must be disabled. Physical-host configurations are unqualified evaluation templates.

## Read first, in order

1. [`AGENTS.md`](AGENTS.md): mandatory agent rules and definition of done.
2. [`docs/00-product-and-decisions.md`](docs/00-product-and-decisions.md): goals, non-goals, decisions, unresolved questions.
3. [`docs/01-architecture.md`](docs/01-architecture.md): system boundaries and configuration ownership.
4. [`docs/02-flake-and-repository.md`](docs/02-flake-and-repository.md): implementable repository layout and Nix module conventions.
5. [`docs/15-delivery-roadmap.md`](docs/15-delivery-roadmap.md): milestones, ordered tickets, and gates.
6. [`docs/19-brand-and-naming.md`](docs/19-brand-and-naming.md): canonical identity and naming conventions.
7. [`agent-prompts/00-kickoff.md`](agent-prompts/00-kickoff.md): exact kickoff request to paste into your coding agent.

## Spec index

| Area | Documents |
|---|---|
| Installation | `docs/03-iso-and-installer.md`, `docs/04-disk-and-recovery.md` |
| Hardware | `docs/05-hardware-and-platforms.md` |
| Desktop | `docs/06-desktop-and-theme.md` |
| User sync | `docs/07-home-sync-and-secrets.md`, `docs/18-personal-profile-integration.md` |
| CLI | `docs/08-kirictl-cli-and-config.md` |
| Performance | `docs/09-performance-center.md`, `docs/10-performance-engine.md` |
| Gaming | `docs/11-gaming-stack.md` |
| Developer compatibility | `docs/12-developer-experience.md` |
| Operations/security | `docs/13-updates-and-security.md` |
| Validation | `docs/14-test-plan.md` |
| Roadmap and agent instructions | `docs/15-delivery-roadmap.md`, `docs/16-agent-workflow.md`, `agent-prompts/` |
| Research | `docs/17-sources-and-verification.md` |
| Branding and namespaces | `docs/19-brand-and-naming.md` |
| Examples | `contracts/` |

## First implementation target

Ship a **VM-installable x86_64 MVP** before touching the XPS/ThinkStation disks. The MVP ISO must boot, connect to a network, guide a disk install using a verified target, reboot into a working Hyprland session, launch a minimal Quickshell panel, and run a `kirictl doctor` check. Add full sync and performance policy next. Never use physical hardware as the first disk-destructive test.

## Critical decisions

- NixOS owns the boot, drivers, system services and global packages; **integrated Home Manager** owns user packages and managed dotfiles; **XDG mutable files** own live widget preferences. No duplicate ownership of the same file.
- The CLI is **`kirictl`**, not `homectl`: `homectl` already belongs to systemd-homed.
- A single pinned flake exposes four hardware templates plus fixed installation targets and ISOs for both architectures; both ISOs have native fixed-VM console installation, installed boot/repair and failure evidence. Architecture guards prevent unsupported feature selections on ARM64.
- Start with stock NixOS kernels, standard binary caches, adaptive power management and measured benchmarks. CachyOS patches, x86-v4 recompilation, alternative schedulers and experimental graphics are **optional experiments**, not baseline requirements.
- Steam/Proton and Gamescope are x86_64-only in this scope; ARM64 VM focuses on installer validation, terminal/development and a graphical session **only if the VM graphics stack supports it**.
- Secure, recoverable installation and reproducible rollback are higher priority than zero-click disk wiping or visually elaborate setup.

## Success metrics

- A second installation reproduces installed packages, NixOS services, declared home programs and desktop defaults from the same revision.
- A terminal, VS Code launched from desktop, and an MCP stdio subprocess can all run a tested Node executable; project-local NVM behavior is explicitly validated.
- Steam launches, Vulkan works, a Proton game starts and GameMode exits cleanly on supported x86_64 hardware.
- Power changes remain reversible and do not stack conflicting governors/managers.
- Failed `kirictl apply` leaves the previous working generation selectable.

## Handoff

Give the entire ZIP to an agent. Say: **“Read `AGENTS.md`, `README.md`, and the complete docs index. Implement only Milestone 0 and Milestone 1 first. Preserve the contracts and record deviations as ADRs.”**
