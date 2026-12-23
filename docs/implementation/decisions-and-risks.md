# Decisions, Risks and Deferred Questions

Date: 2026-11-10. This register separates specification decisions from implementation choices still requiring verification. Hardware facts come from recorded runner/VM observations; physical-host facts remain unresolved.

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
| Limine integration and architecture support | Fixed x86 and ARM VMs accepted | Upstream module/package verified; offline install, detached current/previous boots and EFI rescue repair pass in M1-05 and [M1-07 acceptance](../../tests/reports/2026-11-08-m1-07-acceptance.md). Physical recovery and different-kernel recovery remain unqualified |
| Minimal Btrfs subvolumes and Limine ESP details | M1-04/M1-05 fixed VM accepted | GPT, 1 GiB FAT32 ESP, @root/@home/@nix and actual installed mounts pass; Limine current/previous boot and repair accepted. The initial recovery closure uses the same kernel and does not recover mutable data |
| Secure Boot live and installed trust chains | Before claiming compatibility | Current development ISO requires Secure Boot disabled; signing/enrollment/update/recovery and tamper rejection remain unimplemented. See [ISO policy](installer-iso.md) |
| Safe account-password provisioning | M1-05 fixed VM accepted | Hidden runtime input, protected stdin to chpasswd, locked root and password-required sudo; actual hash absent from installer logs and target store, no credential echo. Broader account choices and production policy remain pending |
| Install journal and partial-disk policy | M1-06 fixed VM accepted | [ADR 0015](../adr/0015-install-journal-and-fail-closed-recovery.md) and [acceptance](../../tests/reports/2026-11-08-m1-06-acceptance.md): bounded root-only checkpoints, filesystem sync for strict no-log-replay retrieval, real stage failure/power cut and refusal/no-write checks. Journal is diagnostic evidence; no resume operation |
| Native ARM64 installer runner | M1-07 fixed VM accepted | [ARM runbook](arm-installer.md): native Ubuntu runner, actual ISO installation/boot/repair/failure acceptance. Packages build in the Nix sandbox; VM tests run as the SSH user because build-user KVM access fails |
| x86 VM graphics and session ownership | M2-01 accepted | [Acceptance](../../tests/reports/2026-11-09-m2-01-acceptance.md): virtio GPU with Mesa llvmpipe renders a real UWSM-managed session; idle/PAM lock and TTY recovery pass. This does not qualify accelerated gaming or physical GPUs |
| Concrete greeter and basic apps | M2-02 accepted | [ADR 0018](../adr/0018-password-greeter-and-offline-apps.md) and [acceptance](../../tests/reports/2026-11-09-m2-02-acceptance.md): greetd/tuigreet named UWSM entry, Foot/Thunar/Firefox, real password login, compositor crash recovery, independent TTY/password sudo recovery and UEFI reboot |
| Human-editable manifest format | Before M3 | Prefer TOML with preserving edits; supplied YAML is illustrative and must map to a strict versioned schema |
| Personal profile schema and package allowlist | M3 | Architecture checks, path/size/ownership validation and no arbitrary Nix/hook execution |
| age versus SOPS and unlock ownership | M3-04 proposed | [ADR 0030](../adr/0030-encrypted-secrets-with-age.md) and [report](../../tests/reports/2026-12-23-m3-04-encrypted-secrets.md): age only, unlocked by the user into memory for one login; SOPS can be added later |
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
| Fixed VM evidence mistaken for general recovery | Passing current/initial previous generation and manual EFI repair does not qualify physical recovery, kernel upgrades, LUKS or general ARM hardware | M1-05/M1-06 and M1-07 qualify only exact native VM fixtures, including no-log-replay diagnosis and fail-closed partial layouts. General resume remains unimplemented; M1a owns unlock |
| Development ISO grants local root | Console access bypasses installed-account restrictions; no Secure Boot trust chain | Keep SSH disabled, use isolated VM-only media, and document rescue access/signing limitations in [ISO policy](installer-iso.md) |
| Disk identity/consent race | Wrong target or changed plan could destroy data | Fixed-VM helper repeats source/device checks, locks execution and binds consent. Disko reopens paths after the exclusive FD closes; this does not eliminate physical hotplug/root-rescue races. Keep physical/general targets disabled |
| Network disappears after formatting | Installation may be incomplete despite successful preflight | M1-05 prebuilds and verifies complete closures and installs without a NIC. M1-06 accepts redacted diagnostic checkpoints and partial-disk refusal. No live mid-install link-drop injection or safe resume is claimed |
| VM disk enumeration order | Concurrent discovery can assign the sentinel to `/dev/sda`; the fixed guard correctly refuses | M1-07 reproduced the earlier preparation failure. Verify the target alone before fixed QMP sentinel attachment on every cold boot; the complete x86 formatter/install/interruption regression passes. Keep exact product identity checks |
| ARM sandbox KVM and VM graphics | User-level console acceptance does not establish sandboxed VM checks or Hyprland readiness | [M1-07 acceptance](arm-installer.md) qualifies native console installation only; retain the observed sandbox permission failure and qualify graphics separately |
| Nested ARM RAM allocation | Lazy allocation repeatedly exceeded preparation limits; the underlying kernel/hypervisor cause is unresolved | The accepted installed harness preallocates the same private 4 GiB through QEMU, preserving all product limits and checks. Keep [ADR 0016](../adr/0016-native-arm-fixed-vm-installer.md) and native evidence with this fixture; qualify other memory setups separately |
| Intermittent guest readiness | One x86 firmware-only boot and one ARM sentinel-readiness failure were not reproduced | Preserve failed evidence. ARM harness waits for the exact serial, with final identity assertion. The final native suites passed; do not infer an established cause or add blind retries |
| First-start browser UX | An extra Firefox offline error tab remains visible even with vendor Welcome suppressed and a user-changeable blank homepage default | Continue investigation before the integrated MVP gate; local pages work and the actual captures retain the failure |
| VM audio logout failure | PipeWire SEGV on logout is present in both earlier accepted M2-02 logs and M2-03 diagnostics; automatic restart is observed | Investigate root cause and explicitly verify audio after fresh login/crash recovery before the integrated MVP gate; no physical-audio claim |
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
| ARM guest graphics | Console fixture uses native KVM/virt, AAVMF and virtio-SCSI; rendered graphics stack remains unknown | Before ARM desktop qualification |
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

## M2-04 state ownership

[M2-04 acceptance](../../tests/reports/2026-11-10-m2-04-acceptance.md) and [ADR 0020](../adr/0020-runtime-preferences-and-theme-tokens.md)
qualify unprivileged strict preferences and atomic updates. Invalid or future
files are preserved and use defaults; mutations refuse them. Advisory locks
coordinate cooperating writers, not uncooperative same-user editors. Live theme
scope is Kiri Shell; other programs retain declarative baseline tokens. Future
Welcome/sync work must preserve this owner and define migration explicitly rather
than adding unknown fields to an existing strict v1 document silently.
