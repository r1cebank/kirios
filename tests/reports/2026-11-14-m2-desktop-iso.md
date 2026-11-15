# M2: fresh-ISO desktop acceptance

VM tests: November 14, 2026; evidence reviewed November 15, Asia/Tokyo. Job timestamps below are UTC. Status: **passed for the fixed disposable x86_64 KVM/UEFI fixture**. The integrated VM MVP is accepted; general hardware installation remains disabled.

## Implemented

The [implementation plan](../../docs/implementation/desktop-iso.md) and [ADR 0023](../../docs/adr/0023-fixed-desktop-installation-media.md) define separate fixed desktop media. `packages.x86_64-linux.desktop-iso` carries prebuilt `vm-desktop-install` and `vm-desktop-recovery` systems. The live environment remains console Kiri Setup; the installed system provides Hyprland/UWSM, greetd and Kiri Shell. Existing console outputs remain available.

InstallPlan v2 adds exactly `vm-desktop` / `x86_64-linux` / `features.desktop=true`. Schema, Rust parser and shared valid/invalid fixtures agree. The executor binds the permitted profile at compile time and rejects cross-profile plans before credentials or consent. Full closure verification precedes the timed source/disk review. Disk identity, typed confirmation, runtime credentials, narrow sudo boundary, durable journal and one-attempt protection remain enforced. Both dependency lockfiles are unchanged.

Firefox uses upstream `DisableTelemetry` to prevent its independent first-use privacy tab while also disabling submission. The blank homepage remains user-changeable. PipeWire uses its supported configuration drop-in to disable only the optional X11 bell adapter that crashed during Xwayland teardown. PCM playback, Xwayland and WirePlumber remain enabled.

Host harnesses use explicit read-only SCSI optical media and exclude guest RAM from emulator core dumps. Fresh prompt handling and binary stdout framing have portable regressions. No installed test agent, shared host store, SSH or autologin is used for desktop acceptance.

## Environment and exact validation

Mac is the source/Git authority. Authorized Linux snapshots, jobs and disposable disks remain under the runner user's Documents directory. The x86 runner is CachyOS under Proxmox/nested KVM, kernel 7.3.1-1-cachyos, eight CPUs and 16 GiB RAM; ARM is native Ubuntu 24.04.4 with KVM, eight CPUs and 16 GiB RAM. Nix is 2.35.4.

Pinned guest/test versions: Linux 6.18.60, Hyprland 0.55.4, Quickshell 0.3, Qt 6.11.2, PipeWire 1.6.6, Firefox 159.0.1, Mesa 26.1.8, QEMU 10.2.4, OVMF 202602, Limine 12.5.2 and Rust/Cargo 1.95. The desktop guest has four CPUs, 4 GiB RAM, virtio/llvmpipe graphics, a 16 GiB target, a separate sentinel disk, virtual HDA audio with discarded host samples and no network device.

All successful desktop/console/check jobs below use snapshot `81380a0be97464f56ba1bfe945b567e5ba0efdfe2ae50c16910323bf25fd6d9c`, source NAR `sha256-D0mVwDLJB0xNfJKMOGunV9dJ//3IdTOea+gfSblIFoQ=`, based on Git `13210ff`. Later changes are documentation/evidence only; product and test files compare identical.

```sh
nix --extra-experimental-features 'nix-command flakes' flake check \
  --all-systems --no-build --no-write-lock-file path:.
nix --extra-experimental-features 'nix-command flakes' build \
  --no-write-lock-file --no-link --print-out-paths -L --max-jobs 1 --cores 4 \
  path:.#checks.x86_64-linux.format \
  path:.#checks.x86_64-linux.install-plan-contracts \
  path:.#checks.x86_64-linux.workflow \
  path:.#packages.x86_64-linux.desktop-iso
```

The successful desktop run invokes the same `tests/vm/install-desktop.py` used by `checks.x86_64-linux.installer-desktop`, directly after Nix exits. It uses pinned Python/Pillow/lz4, QEMU, OVMF and mkfs paths recorded in [selected evidence](evidence/2026-11-14-m2-desktop-iso.json):

```sh
"$KIRIOS_PINNED_PYTHON" tests/vm/install-desktop.py \
  --iso "$KIRIOS_DESKTOP_ISO" --qemu "$KIRIOS_PINNED_QEMU" \
  --firmware "$KIRIOS_PINNED_OVMF_CODE" --variables "$KIRIOS_PINNED_OVMF_VARS" \
  --mkfs "$KIRIOS_PINNED_MKFS" --output "$KIRIOS_EVIDENCE_DIR"
```

These variables denote the recorded immutable store paths and a fresh job output directory; they are explanatory aliases, not product settings. This is a passing normal-user harness run, **not** a claim that the earlier failed native VM derivation passed.

On ARM, the same source passes all-systems flake evaluation, pinned `format`, `evaluation`, `install-plan-contracts` and `workflow` checks for `aarch64-linux`: 23 configuration assertions, seven schema tests and 22 workflow tests. All four accepted M1 installed-system paths compare exactly equal. Job `f287f802f92e4582adf359626f27ee7e` exits 0, 13:18:15–13:21:10 UTC.

Native Rust tests (37 library, 11 CLI) and Clippy passed in job `a697567f11144f31973c1623eb8688a6` using `nix develop --command cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`. Rust/tool sources compare unchanged with accepted source; that job's later VM-driver failure is recorded below. Mac workflow checks pass 21 cases with one Linux-only case skipped.

## Actual desktop ISO acceptance

Job `b2c10ee39d5e4a35a30e5acc58327139` exits 0, **13:17:43–13:39:44 UTC**.

- The actual ISO boots offline. Console-profile, mismatched-password and incorrect-consent requests refuse with complete negative target hashes unchanged. The sentinel also remains unchanged.
- The correct request installs both complete closures through the ordinary live-user sudo boundary. Durable journal reaches completed; source/lock metadata and mounted filesystems are verified.
- The ISO is removed. Limine boots the installed system; normal serial password/sudo and actual greetd password login work. Root remains locked, SSH disabled and account/Home Manager/firewall defaults verified.
- Offline Welcome reads actual local diagnostics. Mouse Finish creates separate persistent dismissal state. Foot creates a file through real terminal input; Thunar creates a folder; Firefox loads a local page. The browser's actual session checkpoint contains only the local page and its expected internal blank page, with no privacy/error tab.
- Virtual PCM playback succeeds at first login, after last-session logout/login, after killing the actual compositor, after cold reboot and in the previous generation. The user-manager PID changes after the last session closes. Every stage verifies the X11 bell adapter is absent from the running PipeWire process. Session and reboot journals have no SEGV/dump signatures.
- Independent TTY2 password login creates its own proof file. A detached cold boot and actual Limine previous-generation boot preserve exact preference and Welcome receipt hashes. Recorded system paths match each installed generation.
- The actual runtime password hash is absent from installer logs and the installed Nix store. No credential echo is detected. No secret value is exported.

ISO: `/nix/store/4a0fwh3arvag4bsmh2lf6nsl2w0pxsdj-kirios-desktop-installer-x86_64.iso/iso/kirios-desktop-installer-x86_64.iso`.

SHA-256: `78fb98013d709ba0f939a2e27e52a77de398250a84cfa1f2b75e24189bbf5dc8`.

## Console safety regressions

x86 job `a0c8a32847844832b14df77e027fe38c` exits 0, **13:39:44–13:57:28 UTC**. Current SCSI harnesses pass formatter/guard tests, successful offline installation, detached current/offline/previous boots, synthetic NAT, protected credentials and EFI repair/repaired boot. Console media rejects desktop plans before writes. Corrupt closure and malformed journal refuse.

Injected installation failure exits 12; same-boot retry exits 11, post-reboot partial-layout retry exits 5. Power cut is an actual killed VM; post-reboot retry also exits 5. Partial-layout diagnosis preserves target bytes and sentinel hashes. No resume action is exposed.

The console ISO is the immutable earlier build from snapshot `cefc318d2ae190cf062c7491442a58a2c761d8353cfac856286e224bfa8e658d`, SHA-256 `2b909754844782093d7c704439fb439749fce656e3e89e5dbace5a6a289b1541`. Strict source comparison permits only documentation/tests and the two desktop-only settings; console capability is disabled and all other product files match. Fresh evaluation proves all four M1 installed paths unchanged.

ARM normal-user job `14bc2df28305472dbfd8d64d7a494ef5` exits 0, **10:54:31–11:00:48 UTC**: actual offline console install/refusals, detached current/offline/previous boots, synthetic NAT, password/sudo/hash audits and EFI repair/repaired boot. Its ISO SHA-256 is `191374c491560dd18a0ee585434990181ab3ef8c53ab05fd800e564919d88c00`. ARM failure/power-cut tests were not repeated in this slice; M1-07 evidence remains historical. ARM Nix build users lack KVM access; the sandboxed VM attempt failed before boot. No host permissions or trust settings changed, and ARM graphics are not qualified.

## Original framebuffer captures

Six original 1280×800 PNGs were personally reviewed and copied byte-for-byte from the passing desktop job. Their hashes are in selected evidence. No generated imagery or retouching was used; the guest clock is UTC.

| Capture | Observation |
|---|---|
| [01 password greeter](screenshots/2026-11-14/m2-desktop-iso/01-password-greeter.png) | ISO-detached installed first boot, before credentials |
| [02 offline Welcome](screenshots/2026-11-14/m2-desktop-iso/02-offline-welcome.png) | Automatic first use and local diagnostics |
| [03 offline applications](screenshots/2026-11-14/m2-desktop-iso/03-offline-applications.png) | Actual Foot/Thunar use and Firefox local page/blank window |
| [04 recovered desktop](screenshots/2026-11-14/m2-desktop-iso/04-recovered-desktop.png) | Compositor recovery; upstream Hyprland update notice remains visible |
| [05 detached reboot](screenshots/2026-11-14/m2-desktop-iso/05-after-detached-reboot.png) | Cold boot/password login, preferences and dismissal preserved |
| [06 previous generation](screenshots/2026-11-14/m2-desktop-iso/06-previous-generation.png) | Actual Limine recovery generation, preferences and dismissal preserved |

Styling is a development baseline. Foot's deprecated `[colors]` warning and the upstream Hyprland update notice are recorded polish tasks; screenshots are not presented as an approved visual direction.

## Failures and corrections retained

| Failed run(s) | Observation and correction |
|---|---|
| `7fc0f1dd…` | Batched mouse input did not finish Welcome; separate actual press/release now passes. |
| `50d70785…` | Assumed browser profile path and interleaved binary framing failed; actual checkpoint discovery and strict framed stdout now pass, with regressions. |
| `68a504d0…` | Stale serial prompt broke repeated login; fresh-prompt/readline handling now passes. Actual browser checkpoint exposed the privacy-notice tab; upstream telemetry policy fixes it in rebuilt media. |
| `a697567f…` | Guest driver assumed unavailable jq; existing host JSON decoding replaces that assertion. Native Rust and evaluation passed before this failure. |
| `33a84564…`, `97de15bd…`, `0a6eb6f2…`, `62d6d72a…` | Preboot emulator failures; host text stacks identify QEMU 10.2.4 AHCI/ATAPI SIGSEGV. Explicit read-only SCSI optical transport passes the complete rerun. No memory dump was exported. |
| `4fa02d8e…` | Functional desktop gates passed, final audio audit failed. Guest text stack identifies `loop_destroy_source -> x11_io_error_exit_handler` in the optional X11 bell adapter. The supported PipeWire property disables that adapter in a newly built ISO; the unchanged no-crash gate now passes. |
| `434f33d6…` | ARM sandbox cannot open KVM; normal authorized user passes the actual VM run. Sandboxed ARM VM execution remains unqualified. |

Cancelled queued/reprioritized jobs contribute no acceptance. Failed runs are not relabelled as passed.

## Security, limits and next work

No host disk is passed to a VM. Installation remains restricted to the fixed virtual disk identity and typed destructive consent. Runtime credentials never enter Git, image inputs or the store; no new root UI/API, arbitrary shell execution or host permission change is introduced. Declarative PipeWire/browser configuration and user-owned runtime preferences remain separate.

The accepted scope is the disposable x86 VM MVP. Physical disks/GPUs/audio, general installation, encryption, ARM graphics and Secure Boot remain unqualified. Audio samples reaching a virtual graph do not prove audible hardware output. Previous-generation testing uses the same pinned kernel and does not qualify cross-release rollback. No further physical hardware facts are needed for this slice.

Next: M3-01 restricted personal-profile/Home Manager contract, followed by conflict-safe sync. In parallel, choose a visual direction from the [desktop design proposals](../../docs/design/desktop-directions.md), define tokens/motion/accessibility states and then implement one measured Quickshell animation prototype. Performance Center remains M5. See the [updated backlog](../../docs/implementation/backlog.md).
