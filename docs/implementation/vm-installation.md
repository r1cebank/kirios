# Fixed VM installation: M1-05

Date: 2026-11-08. Status: fixed disposable x86_64 VM acceptance passed.
See the [native and actual-ISO report](../../tests/reports/2026-11-08-m1-05-acceptance.md).
General installation remains incomplete. The native ARM extension is tracked independently under M1-07; the separate fixed x86 desktop path now passes [fresh-ISO acceptance](../../tests/reports/2026-11-14-m2-desktop-iso.md).

## Scope and configuration

[ADR 0014](../adr/0014-offline-fixed-vm-installation.md) defines the limited path.
The only writable target is the [M1-04 disposable VM fixture](vm-layout.md).
Installation accepts the matching architecture’s fixed account/profile defaults,
with release hashes replaced by those of the running ISO:

| Native architecture | Plan fixture under `tests/fixtures/install-plan/` | Current / recovery configuration |
|---|---|---|
| `x86_64-linux` | `valid-x86.json` | `vm-install` / `vm-recovery` |
| `aarch64-linux` | `valid-arm.json` | `arm-vm-install` / `arm-vm-recovery` |

A general wizard and physical installations remain
unavailable. Existing layouts and automatic retry remain rejected.

The separate [desktop installation path](desktop-iso.md) is accepted for the fixed x86 KVM/UEFI fixture
using `desktop-iso`, `valid-desktop.json` and
`vm-desktop-install` / `vm-desktop-recovery`. Console media cannot execute the
desktop plan, and desktop media cannot execute console plans. These checks run
before password input; the timed source/disk review begins after closure
verification. Do not substitute desktop plans into the accepted console image.

```text
kirios-setup --install-vm-plan FILE
```

The frontend reads a bounded regular file before privilege elevation. Root
independently validates it, verifies prebuilt closure contents, presents the
fixed scripts, collects the account password twice without terminal echo and
requires exact `INSTALL-VM` consent. The phrase binds the immutable plan, disk
observation, format script and installation script. A changed disk, source,
script, unsupported account or expired review prevents formatting.

Each ISO carries its architecture’s prebuilt current/recovery systems listed
above. No target build or network is needed during this fixed installation.
`vm-install` is a separate configuration from the M0 `vm-test` evaluation
placeholder; its hardware/storage module is `installer/profiles/vm-target.nix`.
Both installed generations retain locked root, password-required sudo and no SSH
or autologin. The recovery generation is an initial known configuration with the
same kernel, not a backup of mutable user data.

After success, `/etc/nixos` holds the reviewed source/lock. Select
`/etc/nixos#vm-install` on x86 or `/etc/nixos#arm-vm-install` on ARM for future
explicitly authorized rebuilds. Non-secret
provenance and observed filesystem UUIDs are in `/var/lib/kirios/`. Credentials
live only in the normal protected target shadow database. Do not copy that
file/hash into reports, source, plans, Nix expressions or diagnostic exports.

## Validation

Follow the [Mac/Linux workflow](development-workflow.md). Keep native Cargo
output outside the source, and do not create evidence/build-output files inside
the snapshot before Nix has evaluated its source tree.

```sh
export CARGO_TARGET_DIR="$TMPDIR/cargo-target"
nix --extra-experimental-features 'nix-command flakes' develop --no-write-lock-file path:. --command cargo clippy --locked --all-targets -- -D warnings
nix --extra-experimental-features 'nix-command flakes' develop --no-write-lock-file path:. --command cargo test --locked
nix --extra-experimental-features 'nix-command flakes' flake check --no-write-lock-file --no-build --all-systems path:.
nix --extra-experimental-features 'nix-command flakes' build --no-write-lock-file --no-link --print-out-paths --keep-failed -L path:.#checks.x86_64-linux.installer-install
```

The acceptance harness attaches only newly created target/sentinel files and
private firmware variables. Installation runs without a virtual NIC. Then it
boots with no ISO: normal account login, sudo authorization, actual mount layout,
Home Manager, firewall and synthetic NAT networking; a subsequent boot has no
NIC. It selects and boots the actual previous generation, then deliberately
removes only the VM's fallback EFI file and repairs it from the ISO. A final
ISO-detached boot must pass. Full sentinel hashes must match throughout.
Each transition uses orderly poweroff followed by a fresh QEMU process with the
same disks and firmware variables; this is cold-boot evidence, not an in-place
`systemctl reboot` test.

The harness-generated credential never appears in command text, test source,
exports or saved console logs. Actual hash checks export only success/failure.
Synthetic NAT networking does not qualify physical Wi-Fi or Internet services.

## Failure and rescue boundaries

Formatting and installation share the root-owned lock and per-boot attempt
marker. No automatic retry or post-format resume exists. Error 12 is
`E_INSTALL_FAILED`; private stage logs are under `/run/kirios-installer`. The
existing format exit codes remain unchanged. A failure after formatting requires
manual diagnosis; reboot does not turn a partial layout into an eligible target.

A root rescue operator may repair Limine on this exact disposable fixture by
verifying its serial/size, mounting @root, @home, @nix and ESP, then running the
pinned `nixos-enter --root MOUNT --command
'/nix/var/nix/profiles/system/bin/switch-to-configuration boot'` with
`NIXOS_INSTALL_BOOTLOADER=1`. The acceptance harness records this exact drill and
unmounts the filesystems before booting again. It is not permission to run those
commands on another disk. No physical repair or arbitrary resume is qualified.

The same fixed installation boundary is enabled for native ARM under
[ADR 0016](../adr/0016-native-arm-fixed-vm-installer.md); consult
[ARM acceptance](../../tests/reports/2026-11-08-m1-07-acceptance.md) for its independent
results and runner boundary. Secure Boot is unsupported. Encryption, ARM graphics,
broader account choices and general post-format resume remain pending. Durable
checkpoints and strict no-log-replay diagnostic retrieval are now accepted by
[M1-06](../../tests/reports/2026-11-08-m1-06-acceptance.md); follow the
[journal runbook](install-journal.md) for partial-disk boundaries. No physical host facts are
needed for this fixed VM step.
