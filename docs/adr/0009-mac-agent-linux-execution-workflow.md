# ADR 0009: Mac Agent With Linux Execution Snapshots

Date: 2026-11-07. Status: selected for the development workflow; end-to-end verification recorded separately.

## Context

The AI harness and authoritative checkout run on macOS ARM. KiriOS needs native x86_64 Linux builds and accelerated QEMU tests. The user provided an SSH-accessible CachyOS VM under Proxmox and requires its clone to live under the user's Documents folder. Before product implementation, the user requested an explicit workflow for this split environment.

## Decision

Keep source editing, review, Git commits and pushes on the Mac. Use the existing Linux clone at `$HOME/Documents/kirios` as an execution workspace anchor. Transfer current nonignored source into hash-verified snapshots below its ignored `artifacts/remote/` directory. Each job gets a separate working copy, metadata and logs, and runs as the unprivileged SSH user. Preserve the anchor clone's tracked files and Git index.

Use a small standard-library Python helper in `scripts/dev/remote.py` for configure, doctor, sync, detached start, status/log inspection, cancellation and explicit artifact retrieval. SSH keys stay with the Mac agent; forwarding is disabled and the remote needs no push credential. Host details live in an ignored local configuration file.

Record source content/modes and the Mac Git revision. Verify the snapshot on receipt and before/after use. Serialize builds/tests to fit the guest's resources. Do not mutate an existing source snapshot. Generated files can be fetched into local artifacts and reviewed before import into the authoritative source tree.

## Consequences

Uncommitted work can be tested without remote Git staging, extra commits or overwriting remote user edits. A remote job's snapshot ID is the tested source identity; the anchor clone's HEAD alone is insufficient evidence. Nix runs against `path:.` inside the job and should keep outputs outside source. This avoids requiring Linux Nix builds from macOS or adding general trusted-user privileges to the Nix daemon.

The helper introduces retained snapshots/job directories and requires Python/Git/SSH on the Mac and Python/Nix/QEMU on Linux. It is not a secret scanner or root management API. Its snapshot format currently supports ordinary files only and rejects symlinks. Detached jobs survive normal SSH closure; host restart/session policy can still interrupt them. No product milestone passes because this workflow works.

See [the operating guide](../implementation/development-workflow.md) for commands, source/artifact ownership, interruption and recovery rules. M0 was paused while this workflow was established. The user subsequently resumed M0; see [acceptance evidence](../../tests/reports/2026-11-07-m0-foundation.md).
