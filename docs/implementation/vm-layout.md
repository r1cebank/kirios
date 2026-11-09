# Disposable-VM Disk Layout: M1-04

Date: 2026-11-08. Status: **M1-04 passed** for the fixed x86_64 KVM/UEFI
fixture. [Native and actual-ISO acceptance](../../tests/reports/2026-11-08-m1-04-acceptance.md)
verifies layout, all refusal cases, negative-case no-write hashes and unchanged sentinel.

[ADR 0013](../adr/0013-disposable-vm-layout-executor.md) defines the deliberately
narrow first write-capable boundary. `kirios-setup --format-vm-plan FILE` is an
explicit VM formatting test, not an OS installation command. The default TUI and
the M1-03 validation/review interfaces remain read-only. Do not run the raw Disko
package/script manually on the build host; tests attach only newly created image
files inside the authorized QEMU guest.

## Implemented flow

1. Read a regular file, maximum 32 KiB, as the live user. Forward bytes through
   the exact sudo helper with no filename or arguments. The internal executable
   resides in `libexec`, not the public command search path.
2. Root requires the live `nixos` sudo caller, terminal output, a matching native
   x86_64/aarch64 KVM/UEFI ISO and a private root-owned runtime directory. Lock execution.
   Reject any previous attempt this boot.
3. Independently validate the immutable request, embedded NAR/lock and fresh
   device observation. The only accepted target is `/dev/sda`, 8:0, 16 GiB,
   `QEMU HARDDISK`, serial `KIRIOS_TARGET_01` and its exact known by-id alias.
   Require no detected filesystem or descendants, and all existing safety guards.
4. Show the complete preview and exact immutable Disko format script. The
   `FORMAT-VM` phrase binds serial, plan, observation and script hashes. Read
   consent from the controlling terminal with bounded input and monotonic expiry.
5. Rehash the source, check exclusive device open/rdev/size, collect fresh
   observations and revalidate the session. Recheck script bytes. Create a
   root-only attempt marker before execution; close the exclusive device handle
   before Disko's temporary mounts. Execute the fixed prebuilt format script with
   cleared environment, no stdin, a timeout and root-only logs.
6. Verify observed VFAT/Btrfs child devices and no leftover mounts. Keep the
   attempt marker on every outcome; no automatic retry or resume. The VM harness
   independently verifies GPT/ESP size/type, labels and all three Btrfs subvolumes.

The GPT layout reserves 1 GiB FAT32 for a later Limine installation and uses the
remaining Btrfs partition with `@root`, `@home` and `@nix`. No destroy stage,
persistent target mounts, credentials, bootloader or OS installation occur here.
The pinned Disko CLI's dry-run prints a generated script path; the preview is the
actual script and current observations, not a claimed computed disk diff.

| Exit | Meaning |
|---|---|
| 0 | Fixed VM layout formatted and verified; no OS installed |
| 2 | Unsupported arguments; no root helper arguments are accepted |
| 3 | Unsupported architecture, package or live ISO environment |
| 4 | Invalid privilege/caller/private-directory boundary |
| 5 | Unsafe, foreign, existing or changed target/open identity |
| 7 | Non-terminal, incorrect, canceled or expired consent |
| 8 | Invalid plan or ISO/source mismatch |
| 9 | Device observations unavailable |
| 10 | Formatting or post-format verification failed; do not retry |
| 11 | Concurrent operation or previous per-boot attempt |

Formatting emits human terminal output only. No `--yes`, JSON execution mode,
alternate disk/script/source, output path or approval token is accepted. A
frontend file change after forwarding cannot change root's retained request;
the root preview is authoritative. `/run/kirios-installer` is mode 0700; marker
and logs are mode 0600 and contain no credential input.

The exact helper has a command-specific sudo `!use_pty` setting: request bytes
use stdin and consent uses the caller's controlling terminal. An extra sudo PTY
disconnects this confirmation channel from keyboard input. Other commands retain
their upstream terminal policy. Sudoers parsing and the actual user-to-root ISO
test must pass together; a direct root helper invocation is not acceptance.

## Validation procedure

Use the [Documents-scoped workflow](development-workflow.md). Run pinned
nixfmt/shfmt and retrieve/review corrections before a fresh source sync. Native
acceptance commands:

```sh
export CARGO_TARGET_DIR="$TMPDIR/cargo-target"
nix --extra-experimental-features 'nix-command flakes' develop --no-write-lock-file path:. --command cargo clippy --locked --all-targets -- -D warnings
nix --extra-experimental-features 'nix-command flakes' develop --no-write-lock-file path:. --command cargo test --locked
nix --extra-experimental-features 'nix-command flakes' flake check --no-write-lock-file --no-build --all-systems path:.
nix --extra-experimental-features 'nix-command flakes' build --no-write-lock-file --no-link --print-out-paths -L path:.#checks.x86_64-linux.format path:.#checks.x86_64-linux.evaluation path:.#checks.x86_64-linux.workflow path:.#checks.x86_64-linux.install-plan-contracts path:.#checks.x86_64-linux.installer-format
```

The format ISO scenario includes all preflight and M1-03 review cases, then
tests non-terminal/wrong consent, direct unprivileged helper use, source mismatch,
exclusive-lock refusal, changed alias, correct formatting and repeat-attempt
refusal. Complete target hashes must remain identical through negative cases;
only correct consent may change that image. The complete sentinel hash must
remain identical after shutdown. Save exact source/ISO/firmware identities,
exit codes and layout evidence in `tests/reports/` before closing M1-04.

## Remaining boundaries

Disko reopens fixed paths after the final exclusive-open check; this does not
eliminate hotplug or concurrent root/rescue races. Physical/general targets stay
disabled. The root rescue trust model remains unchanged, with passwordless sudo
and SSH disabled. The marker is per-boot RAM state, not durable recovery; partial
layouts are rejected after reboot. Interruption/recovery belongs to M1-06.

The fixed ARM executor is enabled under [ADR 0016](../adr/0016-native-arm-fixed-vm-installer.md);
its actual formatter and installed-system evidence is tracked in
[the ARM report](../../tests/reports/2026-11-08-m1-07-acceptance.md). Secure Boot remains
unsupported. No physical-host facts are needed for this VM slice.
[M1-05](../../tests/reports/2026-11-08-m1-05-acceptance.md) records the original
x86 installed-system gate; ARM requires its own native evidence.
