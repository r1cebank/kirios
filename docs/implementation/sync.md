# Profile sync (M3-02)

[ADR 0028](../adr/0028-git-profile-sync.md) records the decision. The profile
format and its problem codes are in [profile.md](profile.md).

## Commands

```sh
kirictl sync init URL [--branch NAME] [--json]
kirictl sync pull [--json]
kirictl sync status [--json]
kirictl sync plan [--json]
kirictl sync backup [--dry-run] [--json]
kirictl sync stage DEST [--json]
```

- `init` connects one repository and fetches it. A failed fetch leaves nothing
  connected.
- `pull` fetches again and prints the plan. `rewritten: true` means the
  previous revision is not part of the new history.
- `status` and `plan` work offline from the last fetched revision and write
  nothing. `status` also shows the applied profile.
- `backup` copies conflicting files that have no verified copy yet.
- `stage` writes a stage of the fetched revision, for binding as in
  [profile.md](profile.md).

Addresses: `https://host/path`, `ssh://user@host/path`, `user@host:path` or an
absolute local path. Sign-in comes from your Git credential helper or SSH
agent. For a new SSH host, connect once with `ssh` and check its key first.

## Reading a plan

| `local` | Meaning | Conflict |
|---|---|---|
| `absent` | Nothing is there | No |
| `managed` | A Home Manager link | No |
| `identical` | Your file, same content; Home Manager leaves it | No |
| `modified` | Your own file or link, different content | Yes |
| `blocked` | A directory, special or unreadable file, or a linked parent | Yes |

`change` is `add`, `update`, `unchanged` or `remove`, compared with the applied
profile. A `remove` never conflicts: Home Manager only removes its own links.

## Resolving a conflict

1. `kirictl sync backup`. The plan then shows `backedUp: true`.
2. To keep your version, change the profile repository and pull again.
3. To take the profile's version, move your file aside before the
   administrator applies the stage. An unresolved conflict makes activation
   fail and leaves your file unchanged.

To restore, copy the file back from `files/` in the backup directory; the
original permissions are in its `manifest.json`. Backups are private to you and
are never deleted by KiriOS.

## Files

| Path under `$XDG_STATE_HOME/kirios` | Purpose |
|---|---|
| `sync/repo.git` | Bare cache of the fetched branch |
| `sync/state.json` | Address, branch, revision and fetch time |
| `backups/<time>-<revision>/` | `manifest.json` and `files/<target>` |

To connect a different repository, remove `sync/` and run `init` again. This
does not touch backups or the applied profile.

## Exit codes

| Exit | Codes |
|---|---|
| 2 | `E_ARGUMENTS`, `E_SYNC_URL` |
| 5 | `E_SYNC_CONFLICT`, `E_SYNC_BLOCKED`, `E_SYNC_UNCONFIGURED`, `E_SYNC_BRANCH`, `E_SYNC_STATE`, `E_SYNC_BUSY`, `E_PROFILE_INVALID`, `E_PROFILE_BINDING` |
| 6 | `E_SYNC_FETCH` |
| 8 | `E_SYNC_EXISTS`, `E_SYNC_UNSAFE`, `E_PROFILE_DESTINATION` |
| 9 | `E_SYNC_IO`, `E_SYNC_REPOSITORY`, `E_PROFILE_IO` |

`pull` and `plan` print the plan together with `E_SYNC_CONFLICT` or
`E_PROFILE_INVALID`.

## Tests

| Layer | Where |
|---|---|
| Addresses, hostile commits, history, conflicts, backups, damaged state | `crates/kirios-preflight/src/sync_tests.rs` |
| Exit codes and JSON | `tests/cli.rs` |
| Schema | `tests/contracts/test_sync.py` |
| SSH, HTTPS, offline, backup and activation between two machines | `tests/vm/sync.{nix,py}` (`checks.x86_64-linux.sync-vm`) |
