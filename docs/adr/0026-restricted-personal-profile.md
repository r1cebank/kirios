# ADR 0026: Restricted personal profiles through a validated stage

Date: 2026-11-19. Status: proposed; awaiting user acceptance. Tested in the
fixed x86 VM; see the [M3-01 report](../../tests/reports/2026-11-19-m3-01-profile.md). Refines [personal-profile integration](../18-personal-profile-integration.md).

## Context

A user's personal Git checkout must be able to add command-line tools and
dotfiles to their Home Manager generation. A checkout is untrusted input: it
may contain symlinks, path traversal, executable hooks, Nix code, secrets or
files that collide with state KiriOS already owns. Doc 18 selects a restricted
manifest and a static adapter for v1. M3-01 defines that contract. Cloning and
fetching (M3-02), host overlays (M3-03), secrets (M3-04) and the privileged
apply step (M4-03) are out of scope.

## Decision

**Three stages, one direction.** A profile source is validated and copied into
a *stage*; NixOS reads only the stage.

1. **Source.** A directory with `kirios-profile.json` at its root and the files
   it names. Nothing else in the directory is read. Nix files, scripts and the
   `.git` directory are never evaluated, executed or copied.
2. **Stage.** `kirictl profile stage SOURCE DEST` validates the source and
   writes a new directory: a normalized `manifest.json` and `files/<sha256>`,
   one content-addressed copy per file. `kirictl profile check SOURCE` runs the
   same validation and prints the preview without writing.
3. **Adapter.** The administrator binds a stage to a local user with
   `kirios.profile.users.<name>.stage`. The `profile` NixOS module re-validates
   the stage's manifest in Nix and maps it onto integrated Home Manager:
   `home.packages` and `home.file`. It writes the binding record to
   `/etc/kirios/profiles/<name>.json`, which `kirictl profile status` reads.

**Manifest v1** (`contracts/profile.schema.json`): `schemaVersion`, `name`,
`packages` (catalogue identifiers) and `files` (`source`, `target`). Unknown
fields are refused. There is no field that accepts a Nix expression, a command,
an option path or a URL.

**Catalogue** (`contracts/profile-catalogue.json`), shared by the Rust
validator, the Nix adapter and the contract tests:

- `packages`: the allowed identifiers and their nixpkgs attributes. A package
  that is not available on the host platform is left out of that host's
  generation and named in the binding record; an unknown identifier is refused.
- `fileRoots`: the home-relative targets a profile may manage, either a
  directory prefix ending in `/` or one exact file.
- `reserved`: paths owned by KiriOS or too sensitive for a world-readable
  store: runtime preferences and other `kirios` state, the compositor, shell,
  terminal and session configuration, systemd user units, autostart, SSH and
  GnuPG. Reserved wins over `fileRoots`.

**Validation.** Every source path is walked from an opened root directory one
component at a time with `O_NOFOLLOW`, so a symlink anywhere refuses the
profile. Each file must be a regular, non-executable, non-setuid file with a
single link. Paths use a conservative character set, no empty, `.` or `..`
components and no `.git` component. Limits: 64 KiB manifest, 64 packages,
64 files, 256 KiB per file, 2 MiB in total. Two entries may not share a target,
and no target may be a directory prefix of another. Files containing a PEM or
OpenSSH private-key header are refused as a guard against accidental secret
staging; this is a heuristic, not a secret scanner.

**Content identity.** `contentSha256` is the SHA-256 of the canonical
normalized manifest (packages sorted, files sorted by target, each file
identified by its own SHA-256). `--revision` records an optional Git revision
the caller asserts; it is metadata, not verified by `kirictl`. Both appear in
the binding record.

**Ownership and precedence.** System policy and hardware capability come
first: the adapter cannot add system services, change NixOS options or enable
capabilities. Within the user's home, Home Manager's existing collision check
applies: an unmanaged file already at a target makes the Home Manager unit
fail and the file is left byte-for-byte unchanged. No backup extension is set.
Runtime preferences, tasks and other live state are reserved paths and are
never generated.

**Errors.** `check` and `stage` return a problem list of `{code, entry}` records
(an index into `packages` or `files`) instead of echoing path text from the
untrusted source.

## Consequences

- Staged files enter the world-readable Nix store once a generation is built.
  Profiles must not carry secrets; M3-04 handles secrets separately.
- The catalogue is deliberately small. Adding a package or file root is a
  reviewed change to this repository, not a profile setting.
- Executable dotfiles (shell scripts, hooks) are refused in v1.
- Pure flake evaluation cannot read a stage outside the store. Placing a stage
  in the system configuration workspace and rebuilding is M4-03; until then
  tests and administrators bind a stage path that the flake can read.
- The trusted Nix-flake profile mode in doc 18 remains a separate future
  decision.

## Validation gate

Rust unit tests for every refusal class (symlinks, traversal, absolute paths,
special files, executable and setuid files, hard links, `.git`, limits,
duplicate and nested targets, reserved and unlisted targets, unknown packages
and fields, private-key content) and for stage determinism. CLI contract tests
for exit codes and JSON. Contract tests that the schema, catalogue and fixtures
agree. Evaluation of a bound fixture on both architectures. A native x86 VM
test of the integrated generation: packages on the user's path, files linked
from the store, the binding record and status command, runtime preferences
unchanged across a profile switch, and a pre-existing user file preserved when
a new generation collides with it.
