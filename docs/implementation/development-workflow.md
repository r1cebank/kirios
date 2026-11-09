# Mac Agent and Remote Linux Workflow

Date: 2026-11-07. Scope: the development harness. It was verified before KiriOS implementation; the user subsequently resumed M0. See [foundation operations](foundation.md) for implemented product checks.

## Ownership and Locations

The Codex agent runs on the Mac. The Mac working tree is authoritative for source changes, reviews, commits and GitHub pushes. Linux runs native Nix evaluation/builds and QEMU/UEFI tests. No GitHub credential or forwarded SSH agent is needed on Linux for this workflow.

The remote Git clone is fixed at **`$HOME/Documents/kirios`**, as requested by the user. It is the workspace anchor; the helper does not change its tracked files, branch or index. Current Mac edits are sent as source snapshots below that clone. Do not assume the anchor checkout's HEAD describes uncommitted work being tested.

| Data | Mac | Linux |
|---|---|---|
| Edited source and Git history | Current KiriOS checkout; authoritative | Existing Documents clone; preserved as workspace anchor |
| Connection settings | `.kirios-remote.json`, ignored and mode 0600 | Not transferred |
| Verified source snapshot | Computed from current source on sync | `~/Documents/kirios/artifacts/remote/snapshots/<snapshot-id>/` |
| Job working copy | No automatic source changes | `.../artifacts/remote/runs/<job-id>/work/` |
| Logs/status and temporary VM/build output | Fetched under `artifacts/remote/runs/<job-id>/` | `.../artifacts/remote/runs/<job-id>/`; job-local `tmp/` |
| Nix store | Not required on the Mac | Linux daemon's `/nix/store`; shared by builds |

Snapshots include existing Git-tracked files and nonignored untracked files, including current unstaged edits and deletions. Each file's content/mode and the Mac Git revision are recorded in `.kirios-source.json`. The snapshot ID hashes that manifest. The helper excludes `.git`, its connection config, ignored files and `artifacts/`. It refuses symlinks, nonregular source files, environment-secret filenames and a limited set of recognizable credential patterns. This is a guard, not a comprehensive secret scanner; review source before upload/build.

## One-Time Connection Configuration

Run from the Mac project root:

```sh
python3 scripts/dev/remote.py configure USER@HOST
python3 scripts/dev/remote.py doctor
```

Use an existing SSH alias instead of `USER@HOST` if preferred. Keep ports, identity selection and jump hosts in the Mac's `~/.ssh/config`. The configured host is private local state and must not be committed. SSH uses the existing key/1Password agent with batch authentication, strict known-host checking and agent forwarding disabled. Approve local signing requests if needed. New hosts must first be verified through the normal SSH connection setup.

The doctor checks Linux architecture, prerequisites, Nix daemon access, free space and a diskless QMP-confirmed KVM start. It selects native x86/q35 or ARM64/virt QEMU. Host firmware discovery remains x86-specific; ARM smoke tests use pinned AAVMF from Nixpkgs. Both provided native Linux runners have passed actual KVM VM creation and QMP-confirmed acceleration; ARM command selection also has portable mocked coverage. Tool availability or a doctor pass alone does not prove a NixOS/Limine guest boot or installation. See [the ARM runbook](arm-installer.md) for separate build/ISO/install evidence and the Ubuntu build-user KVM permission boundary.

Keep each runner’s private connection settings under the ignored `artifacts/remote/hosts/` directory, mode 0600. Load the matching configuration into `.kirios-remote.json` before querying or starting that host’s jobs; a job ID belongs to its original runner. Restore the prior selection after a temporary host switch. No host address or private key belongs in committed instructions.

The helper deploys its current driver into the ignored remote artifacts directory. Both sides use Python's standard library; Mac Python/Git/SSH and Linux Python/Git/Nix/QEMU are the prerequisites. No Nix daemon is required on macOS.

## Edit, Sync, Run, Inspect

1. Read AGENTS.md and the owning milestone's contracts. Make a small source change on the Mac.
2. Upload the current source snapshot:

   ```sh
   python3 scripts/dev/remote.py sync
   ```

3. Start an explicit Linux command. `start` prints a job ID and returns after launching the detached runner:

   ```sh
   python3 scripts/dev/remote.py start -- python3 -c 'import platform; print(platform.system(), platform.machine())'
   ```

4. Reconnect for status/logs and fetch evidence using that ID:

   ```sh
   python3 scripts/dev/remote.py status JOB_ID
   python3 scripts/dev/remote.py logs JOB_ID
   python3 scripts/dev/remote.py fetch JOB_ID
   ```

5. Inspect the actual `state` and `exitCode` in status. A successful SSH/client command is not a passing remote job. States include `starting`, `queued`, `running`, `passed`, `failed`, `cancelled` and `interrupted`. Status marks a disappeared worker or changed Linux boot ID as interrupted rather than passed.
6. Record sanitized results in `tests/reports/`, update milestone status and review the diff on the Mac. Commit/push there when authorized. A later snapshot includes these new reports.

The helper checks that source still matches the last synced snapshot before starting a new job. Sync again after edits or a commit, because the manifest includes the Mac revision. A running job continues to use its original snapshot even if the Mac changes. Source changes made within a job remain in that job's work directory; they do not change the snapshot, Mac tree or remote anchor clone.

Keep native compiler outputs outside the working source before evaluating a
`path:.` flake. Git-free Nix path inputs do not honor Git ignore rules: a native
Cargo `target/` created in the work directory would become embedded ISO source.
For jobs combining Cargo and Nix, set `CARGO_TARGET_DIR="$TMPDIR/cargo-target"`
before running Cargo. Keep job evidence creation after ISO evaluation/build, or
in a separate job; `artifacts/` is ignored by snapshot transfer, not by `path:.`.

Commands are passed as argument vectors, without implicit shell evaluation. For shell syntax, explicitly invoke `bash -lc '...'` and quote carefully. Arguments are recorded in status and command output is logged: never pass passwords, tokens or credential URLs in arguments or output. This is an authenticated developer harness running as the normal SSH user, not KiriOS's future privileged management backend.

## Nix Commands for the Foundation

The foundation flake now exists. The named host remains an evaluation template; the real boot check is `checks.x86_64-linux.foundation-vm`. Job work directories have no `.git`, so use `path:.` explicitly. This allows testing nonignored new files without remote staging or dirty-Git source ambiguity.

```sh
python3 scripts/dev/remote.py start -- nix --extra-experimental-features 'nix-command flakes' flake check --no-write-lock-file path:.
python3 scripts/dev/remote.py start -- nix --extra-experimental-features 'nix-command flakes' build --no-write-lock-file --no-link 'path:.#nixosConfigurations.vm-test.config.system.build.toplevel'
```

Use `--no-write-lock-file` after establishing the initial lock so a check cannot silently test updated inputs. `--no-link` avoids result links inside the working source. For VM harnesses, put disks, UEFI variable copies, sockets and screenshots beneath `$KIRIOS_RUN_DIR`, and use only disposable virtual disks. Never attach host block devices. `$TMPDIR` is set to the job's private `tmp/` directory; `$KIRIOS_SOURCE_DIR` is its work directory.

## Bring Generated Source Back Deliberately

Linux must sometimes generate a source artifact, particularly the first `flake.lock`. Fetch specific regular files into ignored local artifacts, then inspect and copy them into the Mac tree. Nothing automatically writes generated source back over local edits.

Future initial-lock example:

```sh
python3 scripts/dev/remote.py start -- nix --extra-experimental-features 'nix-command flakes' flake lock path:.
# After the returned job passes:
python3 scripts/dev/remote.py fetch JOB_ID flake.lock
# Review artifacts/remote/runs/JOB_ID/files/flake.lock, then copy it into the Mac tree.
```

Generated paths passed to `fetch` are relative to the job's `work/` directory. Absolute/traversing paths and symlinks are rejected. Use the helper for logs and small generated files; large ISO/VM artifacts should remain on Linux, with hashes/paths recorded. Transfer a needed large artifact separately with SSH/SCP after checking its size and concrete path.

## Jobs, Concurrency and Recovery

The remote worker starts in a detached process session, with stdin closed and output redirected to job logs. A normal SSH disconnect does not cancel it. The Linux VM itself must remain powered on; host reboot or session-policy termination can interrupt a job. Results are not durable across disk loss. The helper detects interruption when status is queried; it does not automatically rerun anything.

An exclusive file lock serializes execution on this shared Linux VM. Other jobs report `queued`; source uploads and status/log queries remain available. Stop a selected job with:

```sh
python3 scripts/dev/remote.py cancel JOB_ID
```

Cancellation targets that worker's process group with SIGTERM after verifying its status. Test workloads should keep their subprocesses in that group. Deliberately daemonized descendants may need separate inspection. Cancellation is not evidence that an interrupted installer stage is safe to resume.

If source hashes disagree, stop and inspect; no automatic overwrite repairs a changed snapshot. If the remote anchor has user edits, leave them intact and reconcile them explicitly on the Mac. Do not use `git reset --hard`, `git clean`, destructive rsync flags or global process killing as routine recovery.

Artifacts are retained; the helper does not run garbage collection or delete prior jobs. Check free space before large builds. Remove specific old run/snapshot directories only after needed evidence is preserved, jobs are stopped and paths are reviewed. Do not change broad sudo, Nix trust or host disk policy to make the workflow work.

## Agent Operating Sequence

For each slice: inspect Mac changes -> run doctor when host state changes -> edit locally -> sync -> start explicit check/build -> report progress while polling bounded status/logs -> fetch needed evidence -> review/import generated files -> update docs and commit locally. Re-run only checks justified by new edits or failures. Preserve the distinction between evaluation, build, diskless KVM, guest boot, ISO install and desktop gates.

After changing the workflow helper, run `python3 -m unittest discover -s tests/workflow -v` on the Mac, sync, and start the same command as a Linux job. The missing-worker check runs on Linux and is skipped on macOS. Recheck detached execution/cancellation if process handling changes.

The successful workflow smoke report is [2026-11-07 remote workflow](../../tests/reports/2026-11-07-remote-workflow.md). Proceed to product implementation only after this workflow is accepted and M0 is resumed.
