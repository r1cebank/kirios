# M1-01 Development ISO Boot

Date: 2026-11-07 (Asia/Tokyo). Status: **passed** for actual x86_64 UEFI
development ISO boot. M1 as a whole remains incomplete. No Kiri Setup TUI,
guarded installation, partitioning, installed-disk boot or desktop is claimed.

## Implemented

- `installer/iso/default.nix` and `help.txt`: opt-in additions to the locked
  upstream minimal installation image, console help, NetworkManager and
  DNS/TLS/hardware/clock diagnostics, upstream manual NixOS rescue/install tools.
- `flake.nix`: separate live configurations and ISO packages for both Linux
  architectures, public provenance with lock/input/source hashes; no new inputs
  or lock changes. ARM is evaluated, not built or booted.
- `tests/eval/default.nix`: evaluate both live ISO derivations and enforce UEFI,
  no BIOS, no installed Limine module, disabled SSH/RAID assembly/forced ZFS
  imports, enabled firewall and the expected lock digest.
- `tests/vm/{installer-iso.nix,boot-iso.py}`: actual-image UEFI/KVM boot using
  upstream local serial autologin, no test backdoor or replacement kernel,
  no target disk, guest/host metadata comparison and bounded poweroff.
- CI trusted manual boot job includes the ISO check; no hosted run is claimed.
- [ISO operations and Secure Boot policy](../../docs/implementation/installer-iso.md),
  updated handoff, backlog, roadmap, validation and bootloader ADR.

## Source and Environment

Mac source/Git remains authoritative. All Linux work is below the authorized
`~/Documents/kirios` anchor and its ignored hashed snapshots/runs. The anchor
Git revision is `7c151c4f91724a61d0ae584f9c6319ac31ebe63e`; workflow/M0/M1-01
changes remain uncommitted/unpushed. That revision alone does not identify tested
source. Snapshot manifests record file hashes and modes.

| Component | Observed environment |
|---|---|
| Runner | CachyOS x86_64 Proxmox guest, kernel `7.3.1-1-cachyos`, 8 vCPUs, approximately 16 GiB RAM, working nested KVM |
| Agent interface | Mac -> batch SSH, no agent forwarding -> detached serialized Linux jobs |
| Nix | `2.35.4`; existing daemon, no new trust/root configuration |
| Guest | Stock Linux `6.18.60`, Q35, two CPUs, 3072 MiB RAM, virtio network/user-mode NAT |
| Test QEMU / UEFI | Locked QEMU `10.2.4`, OVMF `202602`, fresh disposable variable seed |
| Live boot chain | Upstream GRUB EFI fallback `EFI/BOOT/BOOTX64.EFI`; El Torito catalog contains one UEFI entry, no BIOS entry |
| Installed-system choice | Limine, unchanged; this slice does not install it |
| Secure Boot | Unsupported development image; test firmware exposes no `SecureBoot` variable, so enforcement is not tested |
| Lock SHA-256 | `9b0a26060b9d85b58a0665fc61b406027afaf740950ff44263b441a36310e9a6` |

Locked inputs remain Nixpkgs `c56a87d8e41ce69bd2af57eb35dcc117a9dfca33`,
Home Manager `24f2190587513b9c2f73db112a17844ae912d965` and Disko
`cedd626e11b635470fa6f9fdb8ad79b0075dd7f9`. Disko is not executed. Pinned
upstream sources inspected on Linux: `installation-cd-minimal.nix`,
`installation-cd-base.nix`, `iso-image.nix`, `installation-device.nix`,
`nixos/tests/boot.nix`, and ZFS import options. No project signing key, SSH key,
password, Wi-Fi secret or private builder address is embedded in custom metadata.

## Commands and Results

Nix commands below use the prefix
`nix --extra-experimental-features 'nix-command flakes'`, dispatched through
`python3 scripts/dev/remote.py start -- COMMAND...` in a Linux snapshot work
directory. Status `passed` with command exit zero is required.

| Command after Nix prefix | Result |
|---|---|
| `flake check --no-write-lock-file --no-build --all-systems path:.` | Exit 0; four host configurations, both live configurations/packages, both dev shells/check sets evaluate |
| `build --no-write-lock-file --no-link --print-out-paths -L path:.#checks.x86_64-linux.evaluation path:.#checks.x86_64-linux.format path:.#checks.x86_64-linux.workflow path:.#checks.x86_64-linux.foundation-vm` | Exit 0; ISO/host assertions, pinned formatting, six workflow tests; unchanged M0 Limine boot/reboot result reused from store |
| `build --no-write-lock-file --no-link --print-out-paths -L path:.#checks.x86_64-linux.installer-iso-boot` | Exit 0; actual ISO build and pinned boot harness pass in 27.25 seconds of VM execution |

The first corrected standalone harness invocation used
`python3 tests/vm/boot-iso.py` with explicit `--iso`, `--qemu`, `--firmware`,
`--variables`, `--xorriso`, `--metadata` and `--output iso-smoke` arguments.
Exact store paths/argv are retained in that job's status/evidence. It passed
in 28.02 seconds against the first built ISO. The definitive Nix invocation
above uses the same harness with tool paths resolved by Nix.

Guest assertions and observations:

1. EFI firmware directory exists and architecture is x86_64. The host command
   boots the actual CD-ROM through OVMF with no `-kernel` or direct initrd.
2. Upstream `nixos` serial autologin provides the ordinary local rescue shell;
   `sudo -n` executes read-only checks without a network backdoor.
3. Root is tmpfs; `/iso` is read-only ISO9660; only the live CD-ROM and squashfs
   loop device appear. There is no target/sentinel disk or host block passthrough.
4. NetworkManager and firewall are active; SSH is inactive. Virtio Ethernet has
   `10.0.2.15`, default route through `10.0.2.2`, and gateway ICMP succeeds.
5. Nix, upstream `nixos-install`/`nixos-generate-config`, nmcli/nmtui, timedatectl,
   dig, curl, OpenSSL, jq, lsblk, lspci and lsusb resolve; `nmtui --help` succeeds.
6. Timesyncd is active and NTP support is available. Actual clock state is
   **not synchronized** at inspection; no successful external NTP is claimed.
7. Guest provenance exactly equals the expected flake metadata and correctly
   labels the image `M1-01-rescue-only` with Secure Boot unsupported.
8. Guest requests poweroff, serial reaches `reboot: Power down`, QEMU exits zero.

No external DNS/TLS/cache reachability, Wi-Fi, no-write target-disk guards,
installation, ISO-detached reboot, prior-generation recovery, physical USB boot,
Secure Boot enforcement or desktop graphics is qualified by these checks.

## Job Evidence

| Check | Job / source snapshot |
|---|---|
| Final both-architecture evaluation | `a9f617262cca412e8fbd7e8b17331f83` / `600675fadab97aa7441d5ed89da59716aa789105e3e1ade47de33c08099ca0d4` |
| Native small checks + M0 regression | `a02acdadf4514344a751c090c240ed89` / same `600675…` snapshot |
| First corrected actual-image smoke | `9490959a517e48ceb39206bc5570f36f` / harness snapshot `9c1ff47cab5cebe59c89c2f3ce8bef1479821805ab9a33232a662664e2a907ea`; ISO built from `313a13507d59178d4ab18ffb7c8cf4b4beec43af28dee5757631cd53b49dc386` |
| Final Nix-integrated actual-image check | `2af8334cb2c34e39a1b609a95de0c839` / `9c1ff47cab5cebe59c89c2f3ce8bef1479821805ab9a33232a662664e2a907ea` |

First built/passed ISO:
`/nix/store/k1xn4lscibi3d4gdgyk5zzp18vh1pgnx-kirios-installer-x86_64.iso/iso/kirios-installer-x86_64.iso`,
1,496,860,672 bytes, SHA-256
`0f94e1178e0428259eb0c2f531539b8a7ac8c10d445ab47afa550c01ba56d76b`.
Final Nix-integrated artifact:

- ISO: `/nix/store/cjqxmi23szkq78ya3k2g06hj9dpkc357-kirios-installer-x86_64.iso/iso/kirios-installer-x86_64.iso`.
- Size: **1,496,877,056 bytes** (approximately 1.4 GiB).
- ISO SHA-256: `68826c458a43205d513caaa4756c75fe6b6bfdcfbb01d8d9f816d3f73bb44fbd`.
- Source NAR hash: `sha256-KKGatBxbP15tO5ixl5PAXd1X8wcWpousSwhOPa+LBlE=`.
- Check result: `/nix/store/57ma0fcqk9h1j4g6vx1x015d7n3xwd97-kirios-installer-iso-boot`.
- Check result NAR hash: `sha256-/S7W551gh5+LLoiNEsc2QAXhG/C3iE4QHw1GBKnuVc4=`.
- Extracted GRUB config SHA-256: `84d324e8d4a27234ea69132c1b91b9f78535dba5529c862d649153e826dafdae`.
- Extracted fallback EFI executable SHA-256: `1cd411badd13d1920edbf3eabdca9450a1ddad21fcd1e45db61acc345e71672f`.
- OVMF code SHA-256: `1416200fad6e631b239ec33d64f9cc2f728141925208d8c26acdd9b4571f4908`.
- OVMF variable seed SHA-256: `5d2ac383371b408398accee7ec27c8c09ea5b74a0de0ceea6513388b15be5d1e`.

Full status/logs are retained privately under remote
`~/Documents/kirios/artifacts/remote/runs/<job>/` and fetched Mac
`artifacts/remote/runs/<job>/`. Small evidence includes JSON, serial log, GRUB
configuration and El Torito report. ISO/EFI binaries remain on Linux. These
ignored paths and Nix outputs are not permanent backups or published releases;
no retention roots or automatic cleanup were installed. Later documentation
updates change the source NAR hash and can change the ISO; the exact snapshots
and hashes here identify the tested artifacts.

## Failures, Limitations and Security

- Initial evaluation warned that the pinned upstream ZFS root import default
  forces imports. The live module explicitly disables forced root/all-pool
  imports; both-architecture evaluation with the revised policy passes.
- The first integrated boot reached and passed guest checks but the harness
  sent poweroff before the interactive shell returned to its prompt and stopped
  draining serial. It timed out. The corrected harness issues poweroff within
  the same shell command and continues reading output until QEMU exits. It now
  reaches guest poweroff. No boot or shutdown failure was counted as a pass.
- A quick diagnostic rerun initially used an incorrect xorriso store path and
  failed before boot. It was resolved from pinned Nixpkgs, then the rerun passed.
  The repository Nix check resolves all tool paths automatically.
- Shutdown reports **`Failed unmounting /iso`** before reaching poweroff. The
  medium is read-only and no target disk exists. The cause remains undiagnosed;
  this boot-only pass does not establish installed-target unmount/eject safety.
  Revisit it when implementing the M1 completion/ejection path.
- Upstream local empty-password accounts, passwordless sudo and Nix trust grant
  console users root control. SSH remains disabled and no host port is forwarded.
  Installed-template locked accounts are unchanged. Manual rescue tools remain
  powerful; no physical storage should be attached for development tests.
- Secure Boot must be disabled. Signing/enrollment, payload authentication,
  update/revocation and tamper/recovery tests remain a separate unimplemented
  track. No private key or firmware-policy change was introduced.

No physical host disk, host firmware, source anchor or privileged host policy was
modified. Only ordinary build files/Nix store paths and disposable firmware state
were written. XPS/ThinkStation disk/GPU/Wi-Fi identities remain unknown; no fact
is needed from them for this slice. ARM runtime and hosted CI remain unrun.

Final Mac hygiene checks passed: ISO harness Python syntax, CI YAML parsing,
129 local Markdown link targets and `git diff --check`. No Nix source changed
after the passing native format/evaluation checks; final updates add evidence
and roadmap documentation. Source upload guards exclude connection settings
and collected artifacts. The remote anchor remains unchanged on `main`.

Next: **M1-02**, no-write preflight, minimal Kiri Setup and shared read-only
`kirictl hardware probe`. Stop at this M1-01 boundary; destructive plan/executor
and install/reboot acceptance remain later M1 tickets, LUKS M1a, desktop M2.
