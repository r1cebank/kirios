# Install journal and partial-disk recovery: M1-06

Date: 2026-11-08. Status: fixed disposable x86_64 VM acceptance passed.
See the [native/actual-ISO report](../../tests/reports/2026-11-08-m1-06-acceptance.md)
and its selected fixed-field evidence.

[ADR 0015](../adr/0015-install-journal-and-fail-closed-recovery.md) defines the
fixed-VM boundary. The existing `kirios-setup --install-vm-plan FILE` operation
now writes root-only, fixed-field JSON Lines checkpoints. No new management CLI,
privilege allowlist entry or arbitrary export path is added.

## Locations and meaning

| Location | Meaning |
|---|---|
| `/run/kirios-installer/install-journal.jsonl` | Bounded root-only stream for this live boot; fsynced per event |
| `/var/lib/kirios/install-journal.jsonl` on the target | Atomically persisted checkpoints plus containing-filesystem sync after target mount validation |
| `/run/kirios-installer/{format,install}.log` | Detailed private stage diagnostics; never export these without review |

Records allow only `schemaVersion`, `sequence`, fixed `stage`, optional `binding`,
optional `filesystems` and numeric `errorExit`. Binding contains verified
plan/source/lock/script hashes. Filesystems contains observed ESP/root UUIDs.
No credentials, account fields, raw plan, arbitrary text or subprocess output
are part of the export. Record count is capped at 256 and runtime size at 64 KiB.
Invalid/unsafe journal state returns exit 13, `E_JOURNAL_INVALID`, without
authorizing another destructive attempt. A checkpoint persistence failure
inside the installation script propagates as stage-failure exit 12. A journal
error after writes still requires partial-disk diagnosis; its exit code does
not authorize a retry.

| Phase | Allowed stage names |
|---|---|
| Request and source | `request-started`, `closures-verification-started`, `closures-verified` |
| Review and write boundary | `review-started`, `consent-verified`, `format-started`, `format-verified`, `install-started` |
| Target preparation | `mounts-verified` |
| Generation installation | `recovery-install-started`, `recovery-installed`, `current-install-started`, `current-installed` |
| Runtime account | `credentials-started`, `credentials-installed` |
| Verification and termination | `installation-verified`, `installation-failed`, `cleanup-failed`, `completed`, `failed` |

Sequences span all requests in this live boot. A new `request-started` begins a
new review; the latest binding applies to that reviewed operation. Refused
requests before lock acquisition do not append concurrently to an active stream.

Target `installation-verified` precedes unmounting. Runtime `completed` follows
successful script/cleanup completion. A power cut leaves the last saved stage;
it cannot record a final failure. Neither a started stage nor a completed
generation recovers mutable user data.

## Diagnostic recovery

Use only the documented new-file VM fixture. Do not substitute a physical disk.
On installation failure, keep the image and root-only runtime diagnostics.
After reboot, the normal installer must refuse partial layouts with exit 5;
within the original boot, the attempt marker refuses retry with exit 11.

The actual-ISO harness verifies fixed disk identity, mounts `@root` read-only
with `ro,rescue=nologreplay,subvol=@root`, reads the mode-0600 journal and compares
its source hash and filesystem UUIDs against the running ISO and `blkid`.
Unmount before any later test. The fixed layout and exact mount procedure are
in [VM layout](vm-layout.md) and the harness `tests/vm/install-iso.py`.

This is diagnosis, not authorization to resume. Preserve the partial image,
export only reviewed fixed-field records, and use a newly created blank target
image for a new confirmed install. Do not delete the attempt marker and rerun
formatting. Repair a missing EFI file only for an independently established
complete installation under the [M1-05 runbook](vm-installation.md).

## Validation

Use the [Mac/Linux workflow](development-workflow.md); keep Cargo and build output
outside the source until Nix evaluation/build finishes.

```sh
export CARGO_TARGET_DIR="$TMPDIR/cargo-target"
nix --extra-experimental-features 'nix-command flakes' develop --no-write-lock-file path:. --command cargo clippy --locked --all-targets -- -D warnings
nix --extra-experimental-features 'nix-command flakes' develop --no-write-lock-file path:. --command cargo test --locked
nix --extra-experimental-features 'nix-command flakes' flake check --no-write-lock-file --no-build --all-systems path:.
nix --extra-experimental-features 'nix-command flakes' build --max-jobs 1 --no-write-lock-file --no-link --print-out-paths --keep-failed -L path:.#checks.x86_64-linux.installer-format path:.#checks.x86_64-linux.installer-install path:.#checks.x86_64-linux.installer-failures
```

`installer-failures` runs separate fresh-disk stage-failure and power-cut
scenarios. A rescue-root fixture blocks the fixed install mountpoint for the
first; the second observes a synced durable checkpoint before killing only the
QEMU process after the first-generation-start checkpoint and before completion.
Both boot the ISO again, refuse a partial-disk reinstall, compare full target
hashes around refusal and retain
sentinel hashes. No product failure injection option exists. No physical media
is attached. Full console logs remain ignored; commit only reviewed evidence.

Native ARM runs the same journal contract under
[ADR 0016](../adr/0016-native-arm-fixed-vm-installer.md); its independent
[acceptance report](../../tests/reports/2026-11-08-m1-07-acceptance.md) records actual
interruption results and runner limits. Automatic resume, interruption at every
possible instruction, physical recovery, encryption, Secure Boot and desktop
remain unqualified.
