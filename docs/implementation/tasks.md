# Personal tasks

Date: 2026-11-17. See [ADR 0025](../adr/0025-personal-task-store.md) and the
[experience report](../../tests/reports/2026-11-16-desktop-experience.md).

## Ownership

Tasks belong to the logged-in user at `$XDG_DATA_HOME/kirios/tasks.jsonl`,
falling back to `$HOME/.local/share/kirios/tasks.jsonl`. The directory and file
are created 0700/0600 on the first change. Nothing in NixOS or Home Manager
writes or links this file. The line shapes are published in
[`contracts/tasks.schema.json`](../../contracts/tasks.schema.json).

| Field | Meaning |
|---|---|
| `id` | `t-` and twelve hexadecimal digits, assigned on add |
| `title` | 1 to 200 characters, no control characters |
| `due` | `null`, a local date `YYYY-MM-DD`, or a local minute `YYYY-MM-DDTHH:MM` |
| `done` | `true` exactly when `completed` is set |
| `created`, `completed` | UTC instants `YYYY-MM-DDTHH:MM:SSZ` |

Limits: 500 tasks and 256 KiB.

## CLI contract

```sh
kirictl tasks list --json
kirictl tasks add "Back up project" --due 2026-11-17T17:00 --json
kirictl tasks add "Buy cables" --dry-run --json
kirictl tasks done t-0123456789ab --json
kirictl tasks undone t-0123456789ab --json
kirictl tasks remove t-0123456789ab --json
```

`list` reads only. The other commands change one task; `--dry-run` reports the
result with no filesystem writes. Flags may appear once. A title that begins
with `--` is rejected. Human output is formatted JSON; `--json` emits exactly
one standard envelope on stdout.

Successful `data` contains `tasks`, `source` (`user`, `missing`, `invalid`),
`dryRun` and `changed`. Exit codes: 0 success, 2 invalid arguments, 5 invalid
saved file, unknown identifier, full list or another writer holding the lock,
8 unsafe ownership or path or elevated invocation, 9 filesystem access
unavailable. Error envelopes never echo arguments or file contents.

Changes serialize through `tasks.lock`, write and synchronize a private sibling
file and atomically replace the destination. An invalid, future-version or
oversized file reads as an empty list with a warning; writes are refused and
its bytes are preserved. Move it aside before starting a new list. Do not use
sudo for task commands.

## In the shell

The Today widget in Quiet and Studio lists tasks, completes them by pointer and
adds one from its field; typing `17:00 Title` sets a time today. The shell runs
`kirictl` with an argument vector and never reads or writes the file itself. It
watches the file once it exists and otherwise looks every fifteen seconds.

Not provided: reminders, recurrence, priorities, notes, reordering, removal
from the widget, and any calendar source.
