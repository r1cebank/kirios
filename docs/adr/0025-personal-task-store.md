# ADR 0025: A self-owned personal task store

Date: 2026-11-17. Status: accepted by the user; qualified by unit, CLI and
native x86 VM tests. See the
[experience report](../../tests/reports/2026-11-16-desktop-experience.md).

## Context

The Today widget in the Quiet and Studio design shows tasks. The user asked
whether KiriOS could own the task list instead of depending on a calendar
suite, and chose that. Calendar events are a separate problem with an external
source and are not decided here.

## Decision

Tasks live in one user-owned file, `$XDG_DATA_HOME/kirios/tasks.jsonl`
(falling back to `$HOME/.local/share`). It is data, not configuration, so it is
not part of the runtime preferences document.

- **Format.** JSON Lines. The first line is `{"schemaVersion":1}`; each
  following line is one task with `id`, `title`, `due`, `done`, `created` and
  `completed`. One task per line lets two machines that edit different tasks
  merge by line under Kiri Sync. The line shapes are published in
  `contracts/tasks.schema.json`.
- **Times.** `due` is a local wall-clock date or date and minute with no time
  zone, because a task due at 17:00 means 17:00 wherever the user is.
  `created` and `completed` are UTC instants.
- **One writer.** Every change goes through `kirictl tasks add|done|undone|remove`
  with typed arguments. The store takes an advisory lock, writes a private
  sibling file, synchronizes it and atomically replaces the destination, the
  same pattern as preferences (ADR 0020). The shell never writes the file; it
  runs `kirictl` with an argument vector and reads the result.
- **Strict reading.** A document is accepted whole or not at all: an unknown
  field, duplicate identifier, oversized file or unsupported version makes the
  list read as empty with a warning, and every write is refused until the file
  is repaired. Invalid bytes are never overwritten.
- **Bounds.** 500 tasks, 200 characters per title, 256 KiB per file. Titles may
  not contain control characters.
- **No privilege.** The command refuses to run as root or setuid, requires an
  owned directory that others cannot write, and refuses symlinks and hard
  links. Task titles are user data: they are never interpreted, and error
  envelopes never echo arguments or file contents.

## Consequences

- Nothing outside KiriOS reads this format. Phone or web access needs a later
  export or a CalDAV bridge; the field names map directly onto iCalendar
  to-dos so that stays possible.
- There are no reminders. A due task does not notify unless something is
  running to fire it; none is added here.
- There is no recurrence, priority, notes field or ordering beyond file order.
- Two machines changing the same task still conflict under Kiri Sync and need
  its explicit resolution step.
- The store code duplicates the hardened file handling of the preferences
  store instead of refactoring that accepted module. A shared private-file
  helper is a reasonable later cleanup with both test suites as the guard.

## Validation gate

Unit tests for round trip, private modes, dry run, invalid and future files
preserved byte for byte, symlink and shared-directory refusal, limits and
argument rejection. A CLI test for one JSON envelope, typed errors and no
echoed input. A contract test for the published line schema. In the real VM:
add a task through the Today widget, add another through `kirictl` and see the
shell pick it up, complete tasks by pointer in both experiences, and confirm
the file is a private regular file.
