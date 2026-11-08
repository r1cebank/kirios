# ADR 0013: Fixed Disposable-VM Disko Layout Executor

Date: 2026-11-08. Status: accepted; [M1-04 native/actual-ISO acceptance](../../tests/reports/2026-11-08-m1-04-acceptance.md) passed.

## Context

M1-03's accepted read-only review never authorizes root writes. The pinned Disko
CLI's `--dry-run` builds and prints an executable path; it does not compute a
device diff. Its `format` stage creates missing GPT partitions/filesystems,
whereas `destroy` also attempts teardown. General physical-device race protection
and recovery have not been qualified.

## Decision

Prebuild only Disko's `system.build.format` through its pinned NixOS module.
The fixed configuration targets `/dev/sda`, uses explicit `/dev/sda1` and
`/dev/sda2` partition paths instead of globally ambiguous part-label aliases,
and defines GPT, a 1 GiB FAT32 ESP and remaining Btrfs with `@root`, `@home` and
`@nix`. No destroy or persistent mount stage is invoked. No runtime Nix
evaluation/build or caller-selected Nix configuration is permitted.

Expose `kirios-setup --format-vm-plan FILE` as an explicit experimental VM
operation. The frontend reads the bounded regular file as the caller before
sudo. A private `libexec/kirios-vm-format` helper accepts no arguments, reads
bounded plan bytes from stdin and conducts its own terminal consent review.
The ISO adds an exact no-argument sudo rule for the live `nixos` user. Existing
upstream rescue passwordless root access remains; this rule does not harden that
rescue trust model or authorize installed-system privilege delegation.

Disable sudo's extra PTY only for this exact helper: its stdin carries the bounded
request, while consent uses the caller's original controlling terminal. Keeping
sudo's default extra PTY separates `/dev/tty` from caller keyboard input and
causes confirmation to stall. The exception does not accept caller arguments or
change the privilege policy of other commands.

Require x86_64 KVM/UEFI, the immutable development source, a tmpfs live root and
read-only ISO filesystem. Reject all targets except the known 16 GiB QEMU disk
with serial `KIRIOS_TARGET_01`, the exact by-id alias, `/dev/sda` and major:minor
8:0. Reject detected filesystems, partitions, mounts, holders and all existing
review exclusions. This is one disposable VM fixture, not physical install support
or a proof that unidentified sectors contain no data.

Serialize the root operation using a private root-owned directory and advisory
flock held through completion. Display the full plan/device observation and exact
prebuilt Disko script, with its SHA-256. Require a separate `FORMAT-VM` phrase
containing the serial and full plan, observation and script hashes. The process
retains its own immutable request bytes; changing the caller's original file
cannot change that request. No read-only result/token is accepted. Input and
consent reads have fixed size/deadline bounds; consent retains M1-03's monotonic
expiry and single-attempt semantics.

Repeat source validation, perform an exclusive no-follow block-device open with
rdev/size checks, then collect/compare fresh device observations. Recheck the
script. Before Disko starts, create a protected per-boot attempt marker. Keep it
on success, error or interruption; never automatically retry. Root-only logs
contain only this fixed non-secret formatting operation. Verify observed child
filesystems afterward; VM acceptance independently checks GPT/ESP dimensions,
filesystem labels, Btrfs subvolumes, unchanged sentinel bytes and negative-case
target hashes.

## Consequences and boundaries

The exclusive block-device descriptor must close before Disko temporarily mounts
Btrfs to create subvolumes. Disko reopens fixed device paths; this is **not** an
atomic FD handoff and does not eliminate the final device-open/hotplug race.
Physical/general targets stay disabled. Supporting them requires a separate
reviewed design and adversarial qualification; do not relax these fixture checks
as a hardware-enablement shortcut. Root rescue access can bypass these guards.

The attempt marker is ephemeral and provides no recovery guarantee across
reboot. A partially formatted disk is rejected as an existing layout. M1-06 must
design durable stage recording and interruption/recovery; no resume command is
implemented here. M1-05 must reuse verified layout identity, provision credentials
through protected runtime input, install Limine, detach the ISO and verify boot.
No OS, bootloader, account or desktop is installed in M1-04. Secure Boot remains
unsupported. ARM evaluates the layout but has no formatting executor enabled.
