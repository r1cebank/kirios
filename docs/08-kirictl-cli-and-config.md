# 08 · `kirictl` CLI and configuration contract

`kirictl` is the canonical human/automation control plane for KiriOS. **Do not use `homectl`**: systemd-homed already provides that executable for managing home directories. The UI and CLI should share typed APIs, not duplicate Nix shell snippets.

## Command tree (project proposal)

```text
kirictl status [--json]
kirictl doctor [--json] [--fix --plan-only]
kirictl hardware probe [--json]
kirictl profile list | show NAME | enable NAME | disable NAME
kirictl packages list | add NAME [--scope system|home] | remove NAME | plan
kirictl theme list | set NAME | preview NAME
kirictl widgets list | enable NAME | disable NAME | layout export|import FILE
kirictl performance status|capabilities|mode MODE|auto on|off [--json]
kirictl gaming status|diagnose|session list
kirictl sync status|init URL|plan|pull|backup|stage DEST|push|apply|export|restore
kirictl secrets status|unlock|lock|keygen|encrypt DEST
kirictl apply [--dry-run] [--host NAME]
kirictl generations list | diff A B | rollback [--to GEN]
kirictl update check|plan|apply
kirictl logs [--component installer|performance|sync|desktop]
```

## Operating model

- Commands modifying **live user preferences** can write XDG files without root.
- Commands changing **NixOS state** modify a user-owned *declarative intent manifest* or stage a diff; an authorized privileged service validates and applies the resulting derivation.
- `kirictl apply --dry-run` evaluates and shows flake/source/inputs, package/module changes, services affected and intended generation. Apply requires authorization; no implicit `sudo` from a widget.
- All mutating commands support `--json` machine-readable status where sensible and `--dry-run` unless they only change ephemeral live state.
- Failures leave manifests and generations consistent; use atomic file replace on XDG preferences.
- Avoid writing arbitrary Nix code from unsanitized YAML inputs. Schema keys map to allowlisted Nix modules/packages. Any free-form Nix config editing is an explicit advanced workflow with file review.

## Exit-code contract

| Code | Meaning |
|---:|---|
| 0 | Success |
| 2 | Invalid arguments / schema |
| 3 | Unsupported hardware or feature |
| 4 | Authorization required or denied |
| 5 | Conflict requiring review |
| 6 | Network/cache dependency unavailable |
| 7 | Evaluation/build/activation failed |
| 8 | Unsafe operation rejected |
| 9 | Backend unavailable |

## JSON envelope

```json
{
  "schemaVersion": 1,
  "ok": true,
  "requestId": "req-123",
  "data": { "currentMode": "balanced" },
  "warnings": []
}
```

On error include `{ "ok": false, "error": { "code": "E_UNSUPPORTED", "message": "...", "recoverable": true } }` and omit secret fields.

## First implementation choices

- Language: Rust preferred for typed CLI/service with fast startup; Go acceptable with test coverage. Quickshell/QML for UI.
- Configuration: human-editable TOML or YAML + strictly versioned JSON Schema; prefer TOML for stable round-trip editing or a preserving parser for YAML comments. `contracts/profile.example.yaml` is illustrative.
- Use a `kirictl` client library shared by Welcome, Performance Center and diagnostics.
- Never rewrite `flake.nix` via regex. Render typed configuration into a controlled generated `.nix` overlay or persisted manifest consumed by Nix modules.

## Commands: behavior detail

### `kirictl profile enable gaming`

Validate arch x86_64, runtime graphics capability and user intent; append `gaming` to manifest, show `kirictl apply` diff; do not open Steam automatically or silently switch session.

### `kirictl performance mode performance`

Request temporary change via performance service; show supported/unsupported reasons and active inhibitors. Never claim GPU OC or change kernel. Preserve prior effective state and provide `balanced` reset.

### `kirictl sync pull`

Fetch and show diff. If conflicts exist return exit 5 and require user choice. No automatic `git reset --hard` or `git clean -fd`.

### `kirictl rollback`

Use NixOS generation tooling with clear distinction between changing active generation and selecting a boot generation. Warn that it does not undo user data, external databases, firmware changes or all side effects.

## Abuse tests

Untrusted profile file attempts shell injection, package name injection, symlink/path traversal, concurrent apply and unprivileged access to privileged methods. All should be blocked with structured failures.

## Implemented runtime preference subset

M2-04 adds `kirictl preferences get`, create-only `init` and allowlisted
`set FIELD VALUE`, with `--json` and mutation `--dry-run`. The appearance UI
uses this same unprivileged Rust contract. See the [runtime preference runbook](implementation/preferences.md),
[document schema](../contracts/preferences.schema.json) and
[ADR 0020](adr/0020-runtime-preferences-and-theme-tokens.md). The broader theme/widget
command families above remain proposed; they are not aliases or additional CLIs.

## M2-05 local diagnostics and Welcome subset

`kirictl status [--json]` and `doctor [--json]` collect local Linux observations
without service starts, fixes, network requests or writes. A diagnostic report
with warnings still exits 0; inspect `healthy` and the individual checks.
Unavailable observations stay explicit. `--fix` and the broader management
commands remain unsupported. The status example now describes this implemented
subset rather than invented generation/profile/sync/performance values.

`kirictl welcome get` and `welcome dismiss skipped|completed` share the same JSON
envelope; dismissal supports `--dry-run`. They operate only on a separate
create-only, user-owned first-run receipt under XDG state. See the
[Welcome runbook](implementation/welcome.md), [status schema](../contracts/status.schema.json)
and [doctor schema](../contracts/doctor.schema.json) for scope, recovery and exits.

## M3-02 and M3-03 profile sync subset

`kirictl sync init|pull|status|plan|backup|stage` are implemented, with
`--json`. `push`, `apply`, `export` and `restore` remain proposed. See the
[sync runbook](implementation/sync.md) and
[ADR 0028](adr/0028-git-profile-sync.md). `init --private` connects a second
repository, and a profile can hold settings for named machines
([ADR 0029](adr/0029-profile-hosts-and-private-layer.md)).

## M3-04 secrets subset

`kirictl secrets status|unlock|lock|keygen|encrypt` are implemented, with
`--json`. No command prints a decrypted value. See the
[secrets runbook](implementation/secrets.md) and
[ADR 0030](adr/0030-encrypted-secrets-with-age.md).
