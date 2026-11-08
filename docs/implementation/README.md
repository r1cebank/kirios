# KiriOS Implementation Planning

Last updated: 2026-11-08. Status: M0 and M1-01 through M1-06 passed for the fixed x86_64 VM. Durable checkpoints and fail-closed partial-disk diagnosis are accepted; ARM installation, general resume and desktop remain pending.

## Read and Resume

1. Read [AGENTS.md](../../AGENTS.md), then [the implementation plan](plan.md).
2. Read [the Mac/Linux development workflow](development-workflow.md), then check prerequisites and [the open decisions](decisions-and-risks.md).
3. Read [the accepted maintenance policy](maintenance-model.md) and [current backlog](backlog.md). M1-06 journal/failure/interruption acceptance is recorded; M1-07 now has ARM console preparation and explicit write gates; native ARM64 Linux has not been provided and build/boot/install remain unrun.
4. Follow [the validation guide](validation.md); save actual results in [tests/reports](../../tests/reports/README.md).
5. Update this status and the backlog after each accepted gate. A blocked gate remains incomplete.

## Current State

| Area | Observed state |
|---|---|
| Source | AGENTS.md, README, 20 numbered specifications, four prompts, six contract/example files, original manifest |
| Implementation | Pinned foundation, four host templates, integrated Home Manager and real x86 UEFI boot/reboot; development ISO with Rust probe/preflight, source-bound plan validation, terminal consent and fixed disposable-VM Disko formatting through Kiri Setup. Offline fixed-VM installation, credentials, installed/current/previous boot, rescue repair and durable journal/failure/interruption diagnosis accepted; general installation/resume and desktop pending |
| Version control | Git initialized on `main`; public repository [r1cebank/kirios](https://github.com/r1cebank/kirios) configured as `origin` on 2026-11-07 |
| Planning host | Darwin 27.0.0, arm64; an editing environment, not a verified Linux builder |
| Tools | Git, SSH, Rust/Cargo, Python and Node found; Nix, QEMU, shellcheck, shfmt and nixfmt not found on PATH |
| Remote Linux candidate | CachyOS x86_64 VM under Proxmox, 8 vCPUs, approximately 16 GiB RAM and 307 GiB free; Nix/QEMU and nested diskless KVM smoke test pass |
| Remote checkout | `$HOME/Documents/kirios`, cloned from the public repository; user requires the checkout to remain under Documents |
| Evidence | [M0 acceptance](../../tests/reports/2026-11-07-m0-foundation.md): both-architecture evaluation, negative gates, native checks and real x86 Limine UEFI boot/reboot/network pass; M1-05 now adds actual fixed-VM installation evidence; [M1-01 ISO boot](../../tests/reports/2026-11-07-m1-01-installer-iso.md) also passes |
| Current gate | [M1-06 acceptance](../../tests/reports/2026-11-08-m1-06-acceptance.md): native checks, both-architecture evaluation, actual failure/power-cut diagnosis, strict no-log-replay journal retrieval and refusal/no-write checks passed; normal install/boot/repair regressions and all sentinels pass. Existing [UI screenshots](../../tests/reports/2026-11-08-installer-ui.md) are from the historical M1-04 ISO  [M1-07 preparation](../../tests/reports/2026-11-08-m1-07-preparation.md) passes native checks, both-architecture evaluation and x86 diskless ISO regression; ARM build/boot/install remain unrun |
| Next action | M1-07: qualify a native ARM64 Linux runner and run the prepared diskless UEFI check, then implement/accept ARM installation. While that runner is unavailable, M2-01 can proceed on the accepted x86 fixture with the ARM ticket open |
| Bootloader | Limine 12.5.2 through the locked upstream module; x86 UEFI boot/reboot verified; fixed-VM installed current/previous boot and rescue repair verified; ARM runtime, physical recovery and Secure Boot remain unqualified |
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

> Read AGENTS.md, ADRs 0011–0015, the installation/journal runbooks, M1-06 acceptance and backlog. Resume M1-07 using arm-installer.md and its preparation report. Qualify the native ARM64 Linux runner and prepared diskless UEFI smoke test first; inspect actual disk/firmware facts before enabling ARM writes. Test only fresh disposable VM images. Native ARM64 Linux has not been provided, so separate evaluation from unrun build/boot evidence. If no ARM runner is available, continue M2-01 on the accepted x86 fixture while keeping M1-07 open. Preserve Mac source/Git authority, Documents-scoped Linux jobs and Secure Boot as unsupported.

## Planning Documents

| Document | Responsibility |
|---|---|
| [Development workflow](development-workflow.md) | Mac source/Git ownership, remote snapshots/jobs, evidence and generated-file retrieval |
| [Foundation operations](foundation.md) | M0 outputs, template/test boundaries and commands |
| [Development ISO](installer-iso.md) | M1-01 outputs, boot/access policy, Secure Boot limitation and actual-image test |
| [Read-only preflight](preflight.md) | M1-02 frontends, typed contracts, disk exclusions and network/source checks |
| [Fixed VM installation](vm-installation.md) | M1-05 prebuilt target, runtime credentials, installed boot and rescue acceptance |
| [ARM installer qualification](arm-installer.md) | M1-07 prepared native ARM smoke gate, disabled writes, unrun tests and runner handoff |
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

The original [delivery roadmap](../15-delivery-roadmap.md) retains the canonical M0-M8 ticket IDs. Update implementation status here and in the backlog, and update its checkboxes only when the corresponding acceptance evidence exists. Do not interpret old agent prompts as authorization to exceed the current request.
