# Restricted personal profiles (M3-01, M3-03)

[ADR 0026](../adr/0026-restricted-personal-profile.md) and
[ADR 0029](../adr/0029-profile-hosts-and-private-layer.md) record the decisions.
This page is the working contract: commands, files, ownership and tests. Git
fetching and the private layer are in [sync.md](sync.md). Encrypted secrets
are in [secrets.md](secrets.md). The privileged apply step (M4-03) comes later.

## Files

| Path | Owner | Purpose |
|---|---|---|
| `contracts/profile.schema.json` | Repository | Manifest, stage, report, binding and status shapes |
| `contracts/profile-catalogue.json` | Repository | Allowed packages, target roots and reserved paths |
| `kirios-profile.json` in a profile source | User | The manifest; the only file read unless it names others |
| Stage `manifest.json`, `files/<sha256>` | Whoever ran `stage` | Normalized manifest and validated copies |
| `/etc/kirios/profiles/<user>.json` | NixOS (`kirios.profile`) | Binding record, mode 0444 |

## A profile source

```json
{
  "schemaVersion": 1,
  "name": "personal",
  "packages": ["ripgrep", "jq"],
  "files": [
    { "source": "files/nvim/init.lua", "target": ".config/nvim/init.lua" },
    { "source": "files/gitconfig", "target": ".config/git/config" }
  ]
}
```

`target` is relative to the user's home and must fall under a catalogue root
that is not reserved. Today's roots cover editor, Git, terminal multiplexer,
prompt and tool configuration. Shell start-up files, `~/.local/bin`, systemd
units and anything KiriOS already manages are not allowed. See the catalogue
for the exact list.

### Settings for one machine

An optional `hosts` list adds packages on a named machine, and adds files or
replaces the common one with the same target:

```json
"hosts": [
  {
    "name": "kirios-xps",
    "packages": ["btop"],
    "files": [
      { "source": "hosts/xps/init.lua", "target": ".config/nvim/init.lua" }
    ]
  }
]
```

`name` is the machine's `networking.hostName` in lower case; the `hostname`
command shows it. Nothing can be removed for one machine: list it under the
machines that want it instead. All entries are checked on every machine.

## Commands

```sh
kirictl profile check SOURCE [--host NAME] [--json]
kirictl profile stage SOURCE DEST [--revision REV] [--host NAME] [--json]
kirictl profile status [--json]
```

- `check` validates and prints the preview: normalized packages, each target
  with its size and SHA-256, and the content hash. It writes nothing.
- `stage` does the same and then writes `DEST`, which must not exist. It fills a
  hidden sibling directory and renames it into place, so a failure leaves no
  partial stage. `--revision` is a hexadecimal Git revision recorded as
  metadata; `kirictl` does not verify it.
- `--host` selects another machine's additions; the default is this machine.
- `status` reads the caller's binding record. No record means `bound: false`.

| Exit | Code | Meaning |
|---|---|---|
| 0 | — | Valid (and staged), or status read |
| 2 | `E_ARGUMENTS` | Unsupported command or arguments |
| 5 | `E_PROFILE_INVALID` | Refused; `data.problems` lists `{code, layer, host, field, entry}` |
| 5 | `E_PROFILE_BINDING` | Binding record unreadable, invalid or for another user |
| 8 | `E_PROFILE_DESTINATION` | Stage destination exists or its parent is missing |
| 9 | `E_PROFILE_IO` | Stage could not be written |

Problem codes: `E_PROFILE_MANIFEST_MISSING`, `_MANIFEST_INVALID`,
`_SCHEMA_UNSUPPORTED`, `_NAME_INVALID`, `_TOO_MANY`, `_TOO_LARGE`,
`_PACKAGE_UNKNOWN`, `_PACKAGE_DUPLICATE`, `_SOURCE_PATH`, `_SOURCE_MISSING`,
`_SOURCE_UNSAFE`, `_SOURCE_EXECUTABLE`, `_TARGET_PATH`, `_TARGET_NOT_ALLOWED`,
`_TARGET_RESERVED`, `_TARGET_DUPLICATE`, `_TARGET_NESTED`, `_SECRET`,
`_HOST_INVALID`, `_HOST_DUPLICATE`, `_HOST_UNKNOWN` (this machine has no usable
name). `entry` is an index into `packages`, `files`, `secrets` or `hosts`; `host` is an index
into `hosts` when the entry belongs to one. No text from the source is echoed.

## Binding a stage

```nix
kirios.profile = {
  enable = true;
  users.kirios.stage = ./profiles/kirios;   # a stage directory the flake can read
};
```

A stage of a profile that lists hosts is accepted only on the machine it was
made for. The module re-checks the stage: exact fields, catalogue membership, allowed and
non-reserved targets, unique and non-nested targets, and each file's SHA-256.
Any failure is a NixOS assertion naming the failed rules, so the system does
not build. A catalogued package that is unavailable on the host platform is
left out and listed in `excludedPackages`.

The adapter adds only `home.packages`, `home.file` and the binding record. It
installs `kirictl` system-wide when any user is bound.

## Ownership

- Profile files are links into the read-only Nix store. A user who wants to
  change one edits the profile source and restages.
- If the user already has an unmanaged file at a target, Home Manager's
  activation unit fails and the file is left unchanged. The previous profile
  stays in place. No backup extension is configured.
- Runtime preferences, tasks and other `kirios` state are reserved and are never
  touched by a profile switch.
- Staged files are world-readable once in the store. The secret guard refuses
  PEM, OpenSSH and age private keys only; it is not a scanner.

## Tests

| Layer | Where |
|---|---|
| Refusal classes, normalization, determinism, staging, status (the setgid case is skipped where a build sandbox refuses the bit) | `crates/kirios-preflight/src/profile_tests.rs` |
| CLI exit codes, JSON, reproducible fixture stages, hostile source | `tests/cli.rs` |
| Schema, catalogue and fixture agreement | `tests/contracts/test_profile.py` |
| Opt-in default, both-architecture binding, catalogue availability, hostile stages | `tests/eval/default.nix` |
| Integrated generation, switch, collision, runtime state | `tests/vm/profile.{nix,py}` (`checks.x86_64-linux.profile-vm`) |

Fixtures live in `tests/fixtures/profile/`: three sources, their committed
stages (regenerated byte-for-byte by the CLI test) and four hand-edited hostile
stages that bypass `kirictl`.
