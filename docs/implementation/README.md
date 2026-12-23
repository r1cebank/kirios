# KiriOS Implementation Planning

Last updated: 2026-11-15. Status: M0 and M1-01 through M1-07 passed for the fixed disposable VM fixtures. Native x86_64 and ARM64 console installation, installed Limine boots, EFI repair and failure/interruption diagnosis are accepted. M2-01 also passed an opt-in native x86 UEFI desktop session with virtio/llvmpipe, actual idle lock/PAM unlock and TTY recovery. M2-02 also passed its password greeter, offline basic apps, compositor crash/TTY/password sudo recovery and UEFI reboot with persistent user files. M2-03 also passed Kiri Shell rendering, offline app launching, lock and session/service recovery. M2-04 now passes shared tokens, live appearance preferences and persistence through restart, activation and UEFI reboot. M2-05 offline Welcome and local diagnostics are accepted in the opt-in native x86 fixture. Fresh-ISO desktop installation and recovery now pass for the fixed x86 VM MVP. General installation and resume remain pending.

## Read and Resume

1. Read [AGENTS.md](../../AGENTS.md), then [the implementation plan](plan.md).
2. Read [the Mac/Linux development workflow](development-workflow.md), then check prerequisites and [the open decisions](decisions-and-risks.md).
3. Read [the accepted maintenance policy](maintenance-model.md) and [current backlog](backlog.md). M1-06 journal/failure/interruption acceptance and native M1-07 ARM installation/boot/repair/failure acceptance are recorded. [M2-01 desktop acceptance](../../tests/reports/2026-11-09-m2-01-acceptance.md) passed; [M2-02 greeter/apps acceptance](../../tests/reports/2026-11-09-m2-02-acceptance.md) also passed. [M2-03 Kiri Shell acceptance](../../tests/reports/2026-11-09-m2-03-acceptance.md) passed. [M2-04 acceptance](../../tests/reports/2026-11-10-m2-04-acceptance.md) also passed; [M2-05 acceptance](../../tests/reports/2026-11-11-m2-05-acceptance.md) now passes; the [fresh-ISO M2 gate](../../tests/reports/2026-11-14-m2-desktop-iso.md) now passes.
4. Follow [the validation guide](validation.md); save actual results in [tests/reports](../../tests/reports/README.md).
5. Update this status and the backlog after each accepted gate. A blocked gate remains incomplete.

## Current State

Fresh-ISO desktop integration passed its actual VM tests on November 14 and
was reviewed November 15. The [acceptance report](../../tests/reports/2026-11-14-m2-desktop-iso.md),
[completed plan](desktop-iso.md) and [ADR 0023](../adr/0023-fixed-desktop-installation-media.md)
qualify the fixed disposable x86 KVM/UEFI MVP.

| Area | Observed state |
|---|---|
| Source | AGENTS.md, README, 20 numbered specifications, four prompts, six contract/example files, original manifest |
| Implementation | Pinned foundation, four host templates, integrated Home Manager and real x86 UEFI boot/reboot; development ISO with Rust probe/preflight, source-bound plan validation, terminal consent and fixed disposable-VM Disko formatting through Kiri Setup. Offline fixed-VM installation, credentials, installed/current/previous boot, rescue repair and durable journal/failure/interruption diagnosis accepted; opt-in UWSM/Hyprland desktop accepted in a native x86 VM; password text greeter/basic apps and session/TTY/reboot recovery accepted; minimal Kiri Shell and offline launcher/recovery accepted; shared tokens and mutable preference reload/persistence accepted; offline Welcome, separate first-use state and local diagnostics accepted; fixed-VM fresh-ISO desktop MVP accepted; general installation/resume pending |
| Version control | Git initialized on `main`; public repository [r1cebank/kirios](https://github.com/r1cebank/kirios) configured as `origin` on 2026-11-07 |
| Planning host | Darwin 27.0.0, arm64; an editing environment, not a verified Linux builder |
| Tools | Git, SSH, Rust/Cargo, Python and Node found; Nix, QEMU, shellcheck, shfmt and nixfmt not found on PATH |
| Remote Linux candidate | CachyOS x86_64 VM under Proxmox, 8 vCPUs, approximately 16 GiB RAM and 307 GiB free; Nix/QEMU and nested diskless KVM smoke test pass |
| Remote checkout | `$HOME/Documents/kirios`, cloned from the public repository; user requires the checkout to remain under Documents |
| Evidence | [M0 acceptance](../../tests/reports/2026-11-07-m0-foundation.md): both-architecture evaluation, negative gates, native checks and real x86 Limine UEFI boot/reboot/network pass; M1-05 now adds actual fixed-VM installation evidence; [M1-01 ISO boot](../../tests/reports/2026-11-07-m1-01-installer-iso.md) also passes |
| Current gate | [Fresh-ISO M2 acceptance](../../tests/reports/2026-11-14-m2-desktop-iso.md): offline install, detached password desktop, Welcome/apps, clean virtual audio after logout/compositor failure, TTY/reboot/previous-generation recovery; console safety regressions and both-architecture checks pass; all M1 installed paths remain identical |
| Next action | M3-01 restricted profile manifest and integrated Home Manager adapter: ownership, package/dotfile allowlists, dry-run and hostile-path refusal before sync. Select visual direction, then define tokens/motion and one measured prototype alongside this work |
| Bootloader | Limine 12.5.2 through the locked upstream module; fixed x86 and ARM installed current/previous cold boots and EFI rescue repair accepted. Physical recovery and Secure Boot remain unqualified |
| Live ISO | Upstream GRUB EFI, UEFI only, Secure Boot must be disabled; local rescue autologin, SSH disabled; offline installation accepted only for the fixed disposable VM |

No disks were changed, packages installed, or implementation milestones completed during planning. After planning, the user requested public GitHub publication; Git tracking and the remote were established separately. The original planning report remains a historical record of the environment before that setup.

## Linux Host Readiness

Prefer a native **x86_64 Linux** machine for M0-M2. It may run an existing Linux distribution with Nix; it does not need to run KiriOS. A macOS editor with a remote Linux builder is possible, but a Linux VM test runner is also required. An ARM64 Linux host covers ARM builds and tests; it does not replace native x86_64 validation without explicitly tested emulation.

- Provide Nix with flakes support, Git, outbound access to the chosen sources/caches, and sufficient free build storage.
- Provide QEMU x86_64, OVMF/UEFI firmware, and working KVM access for the test user. If Linux itself runs in a VM, verify nested virtualization before scheduling E2E tests.
- Start with a planning budget of 8 CPU threads, 16-32 GiB RAM and 100 GiB free storage; these are estimates to revisit after the first build, not measured minimums.
- Keep the source checkout and build artifacts on the Linux filesystem. Use only newly created virtual disks; do not pass host block devices through to the guest.
- The provided remote checkout must be under the user's Documents folder: `$HOME/Documents/kirios`. Do not create a second checkout at `$HOME/kirios`.
- Record OS, architecture, Nix/QEMU/firmware versions, virtualization access and storage before the first build. Pin test dependencies through the flake where practical.
- Inspect the new checkout for local instructions and changes. Establish Git tracking locally if it is still absent; repository hosting and pushing remain separate actions.
- Keep any SSH builder credentials outside Git, the flake and build logs. Use a narrowly scoped build account if a remote builder is configured.

Exact provisioning commands depend on the Linux distribution. The original planning session installed no tools; the user subsequently provisioned the Linux guest and corrected Proxmox CPU exposure. The [readiness report](../../tests/reports/2026-11-07-linux-readiness.md) records these stages. See [validation](validation.md) for milestone checks.

## Suggested Next Request

> Read AGENTS.md, docs/18-personal-profile-integration.md, ADR 0023, fresh-ISO M2 acceptance and backlog. Start M3-01 with a restricted personal-profile manifest and integrated Home Manager adapter. Specify ownership, package/dotfile allowlists, dry-run and hostile-path refusal; never import arbitrary cloned Nix or hooks. Preserve accepted VM installation/recovery and runtime preferences. Keep Mac source authority, Documents-scoped Linux jobs and both-architecture checks. Visual direction selection may proceed alongside this work; complex widgets require a measured prototype first.

## Planning Documents

| Document | Responsibility |
|---|---|
| [Development workflow](development-workflow.md) | Mac source/Git ownership, remote snapshots/jobs, evidence and generated-file retrieval |
| [Fresh-ISO desktop integration](desktop-iso.md) | Separate fixed x86 desktop media, immutable profile guard, offline install and detached desktop acceptance plan |
| [Kiri Welcome](welcome.md) | M2-05 offline first-use UI, read-only local status/doctor, create-only XDG state, recovery and acceptance |
| [Runtime preferences](preferences.md) | M2-04 shared tokens, strict schema/CLI, ownership, atomic writes, live appearance and persistence |
| [Personal profiles](profile.md) | M3-01 restricted manifest, M3-03 settings per machine, staging, `kirictl profile` contract and Home Manager adapter (ADR 0026, ADR 0029) |
| [Profile secrets](secrets.md) | M3-04 optional age-encrypted secrets, unlocked in memory with `kirictl secrets` (ADR 0030) |
| [Profile sync](sync.md) | M3-02 Git fetch, status, plan, conflict backup and staging with `kirictl sync`; M3-03 private second repository (ADR 0028, ADR 0029) |
| [Parallels ARM developer install](parallels-arm.md) | Developer ISO and host for trying the desktop in a Parallels ARM64 VM; not a qualified target |
| [Personal tasks](tasks.md) | ADR 0025 task file, `kirictl tasks` contract, limits and the Today widget |
| [Desktop design](desktop-design.md) | Visual direction during M2-05; motion prototype after the M2 gate; staged widgets and measured performance |
| [Kiri Shell](kiri-shell.md) | M2-03 packaging, launcher, session-bound service, recovery and state ownership |
| [Desktop session](desktop.md) | M2-01/M2-02 opt-in UWSM/Hyprland, greeter/basic apps, ownership, bindings and separately accepted fresh-ISO integration |
| [Foundation operations](foundation.md) | M0 outputs, template/test boundaries and commands |
| [Development ISO](installer-iso.md) | M1-01 outputs, boot/access policy, Secure Boot limitation and actual-image test |
| [Read-only preflight](preflight.md) | M1-02 frontends, typed contracts, disk exclusions and network/source checks |
| [Fixed VM installation](vm-installation.md) | M1-05 prebuilt target, runtime credentials, installed boot and rescue acceptance |
| [ARM installer qualification](arm-installer.md) | Native ARM runner, fixed fixture, QMP presentation, sandbox boundary and acceptance sequence |
| [Install journal](install-journal.md) | M1-06 redacted durable checkpoints, failure/interruption diagnosis and partial-disk refusal |
| [VM layout executor](vm-layout.md) | M1-04 fixed disposable-VM Disko format, privilege boundary and acceptance procedure |
| [Current UI and capture](ui-capture.md) | Implemented text UI, real VGA capture procedure and desktop boundary |
| [InstallPlan and consent](install-plan.md) | M1-03 v2 plan, source verification, preview/review, privilege boundary and actual-ISO acceptance |
| [Historical LTS research](lts-evaluation.md) | Provider comparison and candidate evidence; no migration selected |
| [Maintenance policy](maintenance-model.md) | Accepted upstream stable release updates, qualification and maintenance ownership |
| [Sources and updates](sources-and-updates.md) | Exact input revisions, licenses and deliberate lock updates |
| [Plan](plan.md) | Product boundaries, architecture and milestone gates |
| [Backlog](backlog.md) | Ordered implementation slices and acceptance criteria |
| [Validation](validation.md) | Environments, planned checks, failure tests and report format |
| [Decisions and risks](decisions-and-risks.md) | Defaults, unresolved choices and when information is needed |
| [ADR 0007](../adr/0007-delivery-boundaries-and-early-cli.md) | Reconciliation of sequencing conflicts in the original pack |
| [ADR 0008](../adr/0008-limine-bootloader.md) | User-selected Limine bootloader and required integration/recovery tests |
| [ADR 0009](../adr/0009-mac-agent-linux-execution-workflow.md) | Mac agent with isolated Linux execution snapshots |
| [ADR 0010](../adr/0010-multi-year-support-requirement.md) | Historical LTS requirement, superseded by ADR 0011 |
| [ADR 0011](../adr/0011-supported-stable-release-maintenance.md) | Accepted maintenance across supported upstream stable releases |
| [ADR 0012](../adr/0012-install-plan-and-consent.md) | Strict VM plan v2 and read-only in-process consent |
| [ADR 0013](../adr/0013-disposable-vm-layout-executor.md) | Fixed disposable-VM executor and physical/recovery boundaries |
| [ADR 0014](../adr/0014-offline-fixed-vm-installation.md) | Accepted offline fixed-VM install, runtime credentials and Limine recovery |
| [ADR 0015](../adr/0015-install-journal-and-fail-closed-recovery.md) | Accepted diagnostic checkpoints and fail-closed partial-disk policy; no resume |
| [ADR 0016](../adr/0016-native-arm-fixed-vm-installer.md) | Accepted native ARM fixed-VM installation, bounded closure verification, QMP fixture and runner boundary |
| [ADR 0017](../adr/0017-desktop-session-ownership.md) | Accepted UWSM session ownership, opt-in desktop and staged VM qualification |
| [ADR 0018](../adr/0018-password-greeter-and-offline-apps.md) | Password text greeter, named UWSM entry, offline basic applications and independent TTY recovery |
| [ADR 0019](../adr/0019-kiri-shell-session-and-launcher.md) | Session-bound shell, indexed desktop-entry launching, offline assets and audited watchdog advisory |

The original [delivery roadmap](../15-delivery-roadmap.md) retains the canonical M0-M8 ticket IDs. Update implementation status here and in the backlog, and update its checkboxes only when the corresponding acceptance evidence exists. Do not interpret old agent prompts as authorization to exceed the current request.

[ADR 0020](../adr/0020-runtime-preferences-and-theme-tokens.md) records accepted runtime preference ownership, strict validation, atomic updates and the scoped live theme. [ADR 0021](../adr/0021-logout-during-blocked-portal-startup.md) records logout cancellation through the upstream shutdown graph after an exhausted portal-start conflict.

[ADR 0022](../adr/0022-welcome-receipt-and-local-diagnostics.md) records the accepted create-only Welcome receipt, explicit local diagnostic scope and no-fix boundary.
