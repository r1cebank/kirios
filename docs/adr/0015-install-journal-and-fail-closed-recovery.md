# ADR 0015: Redacted checkpoints and fail-closed partial installations

Date: 2026-11-08. Status: accepted for the fixed disposable x86_64 VM.
[Native/actual-ISO acceptance](../../tests/reports/2026-11-08-m1-06-acceptance.md)
passed, including strict no-log-replay retrieval after the filesystem-sync fix.

## Decision

Extend the fixed M1-05 installation operation with a bounded JSON Lines journal.
Do not add a resume command. A surviving journal records observations; it does
not establish that a partially copied Nix store, account database or mounted
filesystem is safe to reuse. The normal installer continues to reject existing
and partial layouts after reboot. Formatting is never retried automatically.

The root executor owns `/run/kirios-installer/install-journal.jsonl`, mode 0600
under its existing root-only directory and exclusive operation lock. Records
contain only a version, sequence, fixed stage enum, optional validated
plan/source/lock/script hashes, observed filesystem UUIDs and numeric error exit.
No raw request, account, password, hash of a password, command diagnostics or
exception text enters this journal. Detailed root-only stage logs stay separate.
Unknown fields/stages, malformed/truncated records, unsafe file metadata, excess
size or more than 256 records fail closed with exit 13, `E_JOURNAL_INVALID`.
The complete runtime stream is limited to 64 KiB. Normal requests append rather
than erase earlier failed reviews. Root rescue operators remain trusted.

After verifying the four target mounts, the fixed script appends checkpoints
before and after each system installation, before/after credential provisioning
and after final verification. Each checkpoint fsyncs the runtime stream, copies
it to a new mode-0600 temporary file under target `/var/lib/kirios/`, fsyncs that
file, atomically renames it to `install-journal.jsonl` and fsyncs the directory
and its newly created target ancestors, then runs `sync -f` on the target
filesystem. File/directory fsync alone can leave Btrfs changes in the tree log;
the filesystem sync is required for the strict no-log-replay rescue check.
A fixed checkpoint notification enters
the private install log only after those syncs complete. The power-cut observer
waits for that notification and performs no target flush itself.
No journal is written to a target before valid target filesystems are mounted.
An interrupted format can therefore leave only RAM diagnostics; this is not
misrepresented as durable pre-format logging or safe resume.

Target `installation-verified` means the system/account/EFI checks passed while
mounted. Runtime `completed` additionally means the script and unmount cleanup
returned successfully. A power cut cannot append its own failure event; the last
durable checkpoint is an incomplete observation. A stale `*-started` event does
not prove that the corresponding operation made no changes.

## Recovery policy

On failure, preserve the partial image and detailed private logs for diagnosis.
After reboot, verify the fixed disk serial/model/size/by-id, use a read-only
`rescue=nologreplay` mount and compare journal source/lock hashes and filesystem
UUIDs to independent observations. This qualifies diagnostic retrieval only.
Do not run target-provided Nix or commands, mount a replacement disk by a global
label, clear the guard and rerun formatting, or treat the journal as authority.

For this disposable fixture, save reviewed diagnostics and replace the virtual
target with a newly created blank image for another fully confirmed installation.
The existing M1-05 manual EFI repair remains qualified only when a complete
installed system is independently established. General post-format resume,
physical disk recovery and user-data salvage are not implemented. This narrows
the proposed resumable-stages contract deliberately rather than exposing an
unverified partial-state rewrite operation.

## Acceptance

Require native schema/redaction/file-boundary tests; the actual ISO's success
path with runtime/durable journal checks; corrupt prebuilt closure and malformed
journal refusals before writes; an actual installation-stage failure; a QEMU
power cut after the durable first-generation-start checkpoint and before
completion; durable journal retrieval after booting
the ISO again; same-boot and post-reboot retry refusals with complete target
hashes unchanged; and unchanged sentinel hashes. Keep the existing actual-ISO
format/review guard regression. Faults are injected only by the disposable test
harness's rescue-root control, never a product flag or caller-supplied script.

## Filesystem reference

Consulted 2026-11-08: [Btrfs mount options](https://btrfs.readthedocs.io/en/stable/Administration.html)
document tree logging for fsync and no-log-replay recovery.
[GNU sync](https://www.gnu.org/s/coreutils/manual/html_node/sync-invocation.html)
distinguishes per-file fsync from `sync -f FILE`, which calls syncfs on the
containing filesystem. The actual pinned ISO interruption test, not this
documentation alone, must establish no-log-replay journal retrieval.
