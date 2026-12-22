# ADR 0027: Save the experience choice as an optional v1 preference

Date: 2026-12-22. Status: requested by the user ("remember my theme"); see the
[report](../../tests/reports/2026-12-22-saved-experience.md) for what was tested.

## Context

Classic, Quiet and Studio were session choices, lost at logout, reboot and any
shell restart. [ADR 0020](0020-runtime-preferences-and-theme-tokens.md) makes
the v1 preferences document strict and complete, so a new required field would
turn every existing file into an invalid one, and a version 2 would need a
migration that rewrites user files.

## Decision

Add one optional field, `experience`, with the values `classic`, `quiet` and
`studio`, to the v1 document.

- **Absent means classic, and classic is written as absent.** Existing files
  stay valid and are not rewritten by an upgrade. Going back to classic restores
  the original v1 form. Every other field is still required, and unknown fields,
  duplicates and other values are still invalid.
- **Same owner and writer.** `kirictl preferences set experience VALUE` is the
  only writer; the shell calls it with an argument vector, as for the accent.
- **The shell shows the choice first and saves it second.** If saving fails, the
  choice holds for the session and the controls show the error. The shell follows
  the saved value only when it changes, so a later accent change cannot undo it.
- **Changes queue.** The shell used to drop a preference change made while
  another was being written. It now writes them in order.
- **At start the shell reads the choice before showing the classic panel**, for
  at most two seconds, so a Quiet or Studio user does not see it flash. A lock
  restored after a crash appears immediately and takes its look when the file has
  been read; it does not wait, and it does not replay the entrance.
- **Reduced motion stays a session choice.**

## Consequences

- A KiriOS generation built before this change treats a file that contains
  `experience` as invalid: it uses defaults and refuses to save, but preserves
  the file. After rolling back, run `kirictl preferences set experience classic`
  from the newer generation first, or remove the field by hand.
- An invalid or removed preferences file also returns the desktop to classic.
- Program defaults outside the shell, and the login greeter, do not follow it.
