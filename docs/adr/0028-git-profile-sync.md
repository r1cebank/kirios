# ADR 0028: Git profile sync through a bare cache

Date: 2026-12-23. Status: accepted. Builds on
[ADR 0026](0026-restricted-personal-profile.md) and refines
[Home sync](../07-home-sync-and-secrets.md).

## Context

M3-01 validates a profile directory and stages it for the administrator. M3-02
must get that profile from a Git repository, show what it would change, and
protect files that are in the way. The repository is untrusted, may be
private, and may be unreachable. Applying a profile needs authorization and is
M4-03.

## Decision

**No checkout.** `kirictl sync` keeps a bare repository under
`$XDG_STATE_HOME/kirios/sync/` and reads the manifest and the files it names
from one commit's objects. The M3-01 validator runs on those bytes unchanged,
through a second source type. Without a working tree, repository hooks,
filters, submodules and symbolic links have nothing to act on. A symbolic link,
submodule or executable entry is refused, as it is in a directory.

**Commands.** `init`, `pull`, `status` and `plan` are names reserved in the
CLI design; `backup` and `stage` are new. `push`, `export`, `restore` and `apply`
stay unimplemented.

**There is no merge.** The cache has no local commits, so `pull` replaces the
fetched revision and reports when the old one is not its ancestor. The plan
compares three things: the fetched profile, the applied binding record and the
files actually in the home directory.

**Transports.** HTTPS, SSH and an absolute local path. An address holding a
password, token, query or option is refused without being repeated. Git's
protocol allowlist blocks every other transport, including after a redirect or
a rewrite in the user's configuration. The user's own Git and SSH
configuration applies to fetches, because it names their credential helper and
keys. Nothing prompts: an unknown SSH host is refused, never trusted on first
use.

**Conflicts.** A path is in conflict when something other than a Home Manager
link is there and its content differs. `backup` copies it to
`$XDG_STATE_HOME/kirios/backups/<time>-<revision>/`, verifies the copy and
leaves the original alone. Only M4-03, with consent, may replace a file.
Directories, special files and paths behind a linked parent are reported as
blocked and left to the user.

**Limits.** One file written by a fetch may not exceed 256 MiB, a fetch stops
after five minutes, received objects are checked and stay packed. Backups
accept files up to 16 MiB.

## Consequences

- `kirictl` now carries Git and OpenSSH in its closure.
- Git's own error text is discarded, because it can repeat remote text. A
  failed fetch gives one general message.
- A repository whose old commits fail Git's object checks cannot be used.
- An SSH key must be unlocked in the agent, and a new host must be accepted
  once with `ssh` first.
- `core.sshCommand` in the user's Git configuration is not used; host settings
  belong in `~/.ssh/config`.
- A commit's signature is not checked. The plan shows its revision, and the
  restricted manifest limits what it can do.
- The plan does not know which packages the host platform lacks; the adapter
  reports those after the build.

## Validation gate

Rust and CLI tests against real repositories: refused addresses, hostile
commits, failed first fetch, rewritten history, lost remote, conflicts, damaged
state and backups. Schema tests. A native x86 VM test with a second machine as
the server: SSH with a key and an unknown host, authenticated HTTPS, offline
use, and conflict, backup and activation of the staged content.
