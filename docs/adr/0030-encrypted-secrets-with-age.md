# ADR 0030: Optional encrypted secrets, unlocked in memory with age

Date: 2026-12-23. Status: accepted. Extends
[ADR 0029](0029-profile-hosts-and-private-layer.md) and settles the open choice
in [Home sync](../07-home-sync-and-secrets.md).

## Context

A profile cannot carry tokens or passwords: applied files are in the
world-readable Nix store. People still want them restored on a new machine. The
repository may be public, and it is untrusted.

## Decision

**age files in the profile.** A manifest may list `secrets`, each a `name` and a
`source` that must be an age file; a plaintext file is refused. They follow the
same order as files: additions for this machine, then the private repository,
win. A profile without secrets needs no key, and nothing else depends on them.

**Never staged.** `sync stage` and `profile stage` leave secrets out, so neither
the secret nor its encrypted form reaches the Nix store, the system
configuration or the administrator. The user's `kirictl` reads them straight
from the fetched commit.

**Unlocked for one login, in memory.** `kirictl secrets unlock` decrypts to
`$XDG_RUNTIME_DIR/kirios/secrets/<name>`, mode 0400, and refuses unless that
directory is the user's own and memory-backed. Logging out or
`kirictl secrets lock` removes them. All secrets unlock or none do.

**The profile picks the name, never the place.** age proves that a file was
encrypted to your key, not who wrote it, and the public key is public. A target
such as `.ssh/config` would let a hostile repository run commands.
Programs are pointed at the fixed path instead.

**One key per user**, at `$XDG_DATA_HOME/kirios/age-key.txt`, mode 0600, created
by `keygen` or copied from another machine. It can be protected with a
passphrase, which age asks for on the terminal. Only native age recipients are
accepted when encrypting; plugin recipients would name a program to run.

**Handling.** Keys and plaintext pass through pipes, never arguments,
environment variables, output or temporary files. Core dumps are disabled.
age's own messages are discarded.

## Alternatives

- *SOPS.* It edits single values inside structured files and supports cloud key
  services. Neither is needed here, and it adds a second format and a large
  program. It can be added later as another kind of source.
- *sops-nix or agenix.* Both decrypt at activation with a key root can read, and
  add an input to the system flake. These are personal secrets, not the
  system's.
- *Decrypting to disk.* Convenient, but it leaves plaintext in backups.

## Consequences

- Unlocking is a step after each login. Programs that start earlier must cope
  without their secret.
- **A lost key cannot be recovered.** Back it up away from the machine.
- Memory can be swapped to disk. Encrypted swap is outside this decision.
- A key without a passphrase is as safe as the user's home directory.
- Removing a secret or a recipient does not undo earlier commits: replace the
  secret itself.
- Names of secrets are visible to anyone who can read the repository.

## Validation gate

Rust tests for keys, wrong and damaged files, all-or-nothing unlocking and
unsafe directories. A native x86 VM test: a secret from a private repository,
real login and logout, another key, a passphrase on a terminal, another local
user, and a search of the stage, home, `/etc`, `/var` and the journal for the
plaintext.
