# Decisions, Risks and Deferred Questions

Date: 2026-11-08. This register separates specification decisions from implementation choices still requiring verification. No hardware facts beyond the supplied specification have been inferred.

## Settled by the Specification

- KiriOS / `kirios` / `kirictl` naming; one public management CLI.
- NixOS with integrated Home Manager; separate user-owned runtime preferences.
- Specified initial release branches: NixOS 26.05 and Home Manager release-26.05. M0 selected real commits and Disko revision; see [locked sources](sources-and-updates.md).
- Stock supported kernel and generic VM defaults before hardware tuning.
- VM-only destructive tests first; live device identity checks and exact typed consent remain mandatory.
- Restricted manifest/static adapter for personal profiles, with explicit conflict handling and no automatic arbitrary Nix import.
- x86_64 gaming only when real graphics capabilities are verified; ARM can use console/fallback graphics.

## Planning Choices

| Choice | Rationale / follow-up |
|---|---|
| Public GitHub repository: r1cebank/kirios | Explicit user request on 2026-11-07; local `main` branch and `origin` established; workflow/M0/M1-01 checkpoint committed as `92db4ce`, not pushed at that checkpoint |
| Supported upstream stable releases | Explicit user acceptance on 2026-11-08; [ADR 0011](../adr/0011-supported-stable-release-maintenance.md) supersedes the LTS prerequisite; existing NixOS 26.05 pin remains |
| Limine installed-system bootloader | Explicit user selection on 2026-11-07; verify locked upstream integration and VM boot/recovery in M0/M1; see [ADR 0008](../adr/0008-limine-bootloader.md) |
| Mac agent/source with remote x86_64 Linux execution | User-selected setup; [workflow](development-workflow.md) and [ADR 0009](../adr/0009-mac-agent-linux-execution-workflow.md) define hashed snapshots, detached jobs and explicit generated-file retrieval |
| M0/M1 first; MVP at M2 | Reconciles initial-deliverable wording with sequential gates; see [ADR 0007](../adr/0007-delivery-boundaries-and-early-cli.md) |
| Small read-only CLI subset before M4 | M1 needs probes and M2 needs doctor/status; expand the same typed Rust CLI later |
| Rust for installer/CLI, QML for shell | Follows the preferred typed runtime in the specification; choose minimal dependencies when implementation starts |
| One unencrypted VM disk layout first | Proves installation before adding encryption/key handling; never imply it is the final laptop recommendation |
| Development trust rooted in ISO-pinned source | Enables reproducible local VM testing without production signing keys; publishing still requires signed release trust |
| Keep original pack and planning separate | Numbered documents define requirements; this folder records execution and status; MANIFEST.json preserves original pack provenance |

## Decisions Due During Implementation

| Decision | Due | Evidence needed / safe default |
|---|---|---|
| Linux distribution, runner ownership and artifact storage | Before M0 | Nix installation and actual KVM/UEFI launch; isolated disposable virtual disks |
| CI runners and workflow permissions | Before remote CI | Repository is now [r1cebank/kirios](https://github.com/r1cebank/kirios); choose isolated native runners and minimal workflow permissions |
| Locked revisions and option compatibility | M0-01 resolved | [Source policy](sources-and-updates.md) records exact commits/licenses; M0 evaluates both architectures and native boot |
| Successor stable release qualification | Before current upstream support ends | [Maintenance policy](maintenance-model.md): reviewed lock/options/state migrations, both-architecture evaluation and native boot/upgrade tests; keep Home Manager aligned |
| InstallPlan identity/fingerprint and privilege transport | M1-03 and fixed-VM M1-04 accepted | [ADR 0012](../adr/0012-install-plan-and-consent.md) defines v2 source/plan/device binding and private read-only consent. [Native/ISO acceptance](../../tests/reports/2026-11-08-m1-03-acceptance.md) passed; [ADR 0013](../adr/0013-disposable-vm-layout-executor.md) and [M1-04 acceptance](../../tests/reports/2026-11-08-m1-04-acceptance.md) qualify the private helper, serialized consent and final checks for one VM fixture; physical/general targets remain disabled |
| Limine integration and architecture support | M0/M1-05 accepted for x86 VM | Upstream module/package verified; actual offline install, detached current/previous boot and rescue repair pass in [M1-05](../../tests/reports/2026-11-08-m1-05-acceptance.md). ARM build/boot and physical recovery remain unqualified |
| Minimal Btrfs subvolumes and Limine ESP details | M1-04/M1-05 fixed VM accepted | GPT, 1 GiB FAT32 ESP, @root/@home/@nix and actual installed mounts pass; Limine current/previous boot and repair accepted. The initial recovery closure uses the same kernel and does not recover mutable data |
| Secure Boot live and installed trust chains | Before claiming compatibility | Current development ISO requires Secure Boot disabled; signing/enrollment/update/recovery and tamper rejection remain unimplemented. See [ISO policy](installer-iso.md) |
| Safe account-password provisioning | M1-05 fixed VM accepted | Hidden runtime input, protected stdin to chpasswd, locked root and password-required sudo; actual hash absent from installer logs and target store, no credential echo. Broader account choices and production policy remain pending |
| Install journal and partial-disk policy | M1-06 fixed VM accepted | [ADR 0015](../adr/0015-install-journal-and-fail-closed-recovery.md) and [acceptance](../../tests/reports/2026-11-08-m1-06-acceptance.md): bounded root-only checkpoints, filesystem sync for strict no-log-replay retrieval, real stage failure/power cut and refusal/no-write checks. Journal is diagnostic evidence; no resume operation |
| Native ARM64 installer runner | M1-07 open | [ARM runbook](arm-installer.md): architecture-specific metadata/help and native diskless UEFI check prepared; build/boot/install remain unrun, live plan review and writes remain x86-only |
| Concrete greeter and VM virtual GPU | M2 | Pinned upstream options and a rendered Hyprland session with recovery |
| Human-editable manifest format | Before M3 | Prefer TOML with preserving edits; supplied YAML is illustrative and must map to a strict versioned schema |
| Personal profile schema and package allowlist | M3 | Architecture checks, path/size/ownership validation and no arbitrary Nix/hook execution |
| age versus SOPS and unlock ownership | M3 optional secret restore | User credential flow, restrictive deployment and failed-unlock tests; skip remains functional |
| Performance orchestration/API | M5 | Reuse upstream power service; custom privileged API only when required and tested |
| Signing and update custody | Before M8 publishing | Owner, trusted public keys, private-key handling and revocation/recovery process |

## Risks and Blockers

| Risk | Impact | Mitigation / trigger |
|---|---|---|
| Mac cannot run target Linux builds natively | Local editing/portable checks do not validate x86_64 NixOS | Verified remote workflow now passes native checks and actual fixed-VM offline installation/boot/recovery; Mac remains source/Git authority |
| Mac SSH agent can become locked | Runner jobs require the existing agent to sign | The November 8 signing block was resolved after user unlock; M1-03 native/ISO acceptance passed. Keep credentials outside source and restore the existing agent if signing fails again |
| CI execution not verified | Local CI definitions do not establish hosted-runner success | Immutable actions and hosted jobs are defined; publish/run separately and record actual results. No personal runner accepts PR code |
| Current upstream release reaches end of support | An unchanged pin may retain unpatched vulnerabilities | Upstream support ends 2026-12-31; review security updates and qualify the successor stable release before then under [ADR 0011](../adr/0011-supported-stable-release-maintenance.md) |
| LTS label mistaken for full desktop coverage | Unmaintained desktop, gaming or separate dependencies despite a maintained base | Establish covered closure and KiriOS-owned exceptions; attribute availability and evaluation are not support commitments |
| External services can block preflight | Actual network/time/source outages must prevent readiness | M1-02 [online/offline acceptance passed](../../tests/reports/2026-11-08-m1-02-acceptance.md) after correcting source fingerprint validation; preserve fail-closed checks and distinguish fixtures from real observations |
| Published examples are not locked implementations | Wrong option names or schema assumptions could block build/boot | Inspect exact pinned sources and run real native checks |
| Fixed VM evidence mistaken for general recovery | Passing current/initial previous generation and manual EFI repair does not qualify physical recovery, kernel upgrades, LUKS or ARM | M1-05/M1-06 qualify only their exact fixture, including no-log-replay diagnostic retrieval and fail-closed partial layouts. General resume remains unimplemented; M1a owns unlock and ARM needs its own native runner |
| Development ISO grants local root | Console access bypasses installed-account restrictions; no Secure Boot trust chain | Keep SSH disabled, use isolated VM-only media, and document rescue access/signing limitations in [ISO policy](installer-iso.md) |
| Disk identity/consent race | Wrong target or changed plan could destroy data | Fixed-VM helper repeats source/device checks, locks execution and binds consent. Disko reopens paths after the exclusive FD closes; this does not eliminate physical hotplug/root-rescue races. Keep physical/general targets disabled |
| Network disappears after formatting | Installation may be incomplete despite successful preflight | M1-05 prebuilds and verifies complete closures and installs without a NIC. M1-06 accepts redacted diagnostic checkpoints and partial-disk refusal. No live mid-install link-drop injection or safe resume is claimed |
| Single unreproduced VM preparation failure | Test reliability remains uncertain despite a later complete passing run | M1-06 report retains the failed run, seven successful diagnostic boots and new preparation-line diagnostics; inspect any recurrence before claiming a fix |
| ARM runner or usable VM graphics unavailable | ARM runtime support or Hyprland readiness remains unproven | [M1-07 preparation](arm-installer.md) keeps ARM executors disabled, provides a native diskless smoke definition and records build/boot/install as unrun; graphics remains separate |
| Profile/desktop/CLI dependencies cross milestones | Duplicate implementations or nonfunctional onboarding | Early shared read-only CLI and integrated HM foundation; later capability expansion remains gated |
| Untrusted profile or privileged control input | Code execution, path traversal or escalation | Restricted manifests, known option/package mappings, narrow authorization and adversarial tests |
| Rebuild/rollback mistaken for data recovery | User files or mutable service data can be lost | Off-host backups and tested recovery; document generation/snapshot limits |
| Hardware power/GPU behavior unknown | Unsafe driver or unsupported control assumptions | Read-only discovery when the relevant stage begins; do not guess from product names |

## Information Needed Later

Do not request these facts to unblock initial VM work.

| Area | Needed facts | Ask when |
|---|---|---|
| XPS | Exact model, PCI/GPU/Wi-Fi IDs, display, storage topology and backup state | Before real power/GPU tests or physical-host qualification |
| ThinkStation | Xeon SKU, exact RTX 6000 generation/PCI ID, firmware/Secure Boot, monitors and disks | Before selecting GPU/compute driver and real gaming tests |
| ARM guest | VM platform, guest firmware, virtual devices and graphics stack | Before ARM runtime validation |
| Personal sync | Repository URL, authentication, intended file ownership and secret provider | M3 integration; use local fixtures first |
| Branding | Logo/assets, licenses and visual preferences | Desktop polish; keep minimal defaults replaceable |
| Physical installation | Verified target identity, off-host backup and explicit erase phrase | Only after VM acceptance and at the actual destructive boundary |

## Upstream Planning References

Consulted on 2026-11-07; these are planning references, not substitutes for locked-source evaluation:

- [NixOS 26.05 announcement](https://nixos.org/blog/announcements/2026/nixos-2605/) confirms release and lists support through 2026-12-31.
- [Home Manager NixOS integration](https://nix-community.github.io/home-manager/nix-flakes/nixos.html) describes the module integration pattern; verify the chosen release branch when locking.
- [Nix remote builds](https://nix.dev/manual/nix/stable/advanced-topics/distributed-builds.html) describes separate supported build platforms, including Linux builders used from macOS.
- [QEMU system introduction](https://www.qemu.org/docs/master/system/introduction.html) lists KVM as Linux acceleration and HVF as macOS acceleration; emulation is a distinct test configuration.
- [Disko quickstart](https://github.com/nix-community/disko/blob/master/docs/quickstart.md) documents explicit target selection and destructive formatting. Use the locked revision during implementation.
