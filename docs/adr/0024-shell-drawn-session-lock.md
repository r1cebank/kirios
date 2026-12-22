# ADR 0024: Shell-drawn session lock for Quiet and Studio

Date: 2026-11-17. Status: accepted by the user for Quiet and Studio; qualified
only in the native x86 VM fixture (job `4c575b4d8ce743eeb0e1db32478a59f4`). See the
[experience report](../../tests/reports/2026-11-16-desktop-experience.md).

## Context

The Quiet and Studio lock designs need drawing that Hyprlock does not offer:
composed vector artwork, per-experience layout and an unobscured failure
state. The user chose to draw the lock in Kiri Shell. Hyprlock is the existing,
accepted locker and stays the locker for the classic experience.

A lock screen is a security boundary. The risks of moving it into the shell
are that the shell is a larger program that can crash, that it handles a
password, and that two lockers now exist.

## Decision

Kiri Shell draws the lock for Quiet and Studio using the compositor's
`ext-session-lock-v1` protocol (Quickshell `WlSessionLock`) and authenticates
through PAM (Quickshell `PamContext`) with a dedicated `kirios-lock` PAM
service that has the same default policy as `hyprlock`.

- **One entry point.** `loginctl lock-session`, the idle timer and suspend all
  run one private helper, `kirios-session-lock`. It records a marker in
  `$XDG_RUNTIME_DIR`, asks the shell to lock over IPC, and if the shell declines
  (classic) or does not answer, removes the marker and starts Hyprlock. A
  machine therefore always locks, with or without a working shell.
- **The compositor holds the lock, not the shell.** Under the protocol a lock
  client that dies leaves the session locked. `misc:allow_session_lock_restore`
  is enabled so a new client may take the lock over. The shell service already
  restarts on failure; on start it reads the marker and locks before drawing
  anything else. The marker lives on the per-login runtime tmpfs, so it never
  survives logout or reboot.
- **Unlock only on PAM success.** The shell releases the lock and removes the
  marker only when PAM reports success. Any other result keeps the lock and
  shows a failure message that the artwork cannot cover.
- **Password handling.** The password exists in one text field and one PAM
  response. It is cleared after every attempt, is never logged, sent over
  shell IPC, written to disk or placed in a process argument.
- **Nothing privileged is added.** The helper and the shell run as the desktop
  user. PAM verifies the user's own password through the usual setuid helper.
  There is no new root action, sudo or Polkit rule, and no public CLI.
- **The lock surface is read-only otherwise.** It shows the time, date and the
  current track title. It offers no media, network or session controls.

## Consequences

- Two lockers exist. Which one draws depends on the session experience, and a
  restored lock after a shell crash uses the shell's lock, briefly in the classic
  palette until the saved experience is read
  ([ADR 0027](0027-saved-experience.md)).
- `allow_session_lock_restore` lets any client of the same user take over a
  dead lock. That is the same trust boundary as today: a process running as
  the user inside the session can already start Hyprlock.
- If the helper's IPC call and a shell restart race, both lockers may ask for
  the lock. The compositor grants one. The worst observed outcome expected from
  this is a second unlock prompt, not an unlocked session; it has not been
  reproduced or tested.
- If the shell hits its restart rate limit while locked, the session stays
  locked with no client. Recovery is the existing password TTY
  (Ctrl+Alt+F2), where `systemctl --user reset-failed kirios-shell.service` and
  a start bring the lock back.
- PAM policies beyond a password prompt (fingerprint, hardware keys, account
  lockout messages) are passed through as text but were not exercised.

## Validation gate

In the real UEFI VM: lock from the bar in Studio and by `loginctl lock-session`
in Quiet; confirm the compositor reports locked and Hyprlock is not running;
confirm a wrong password keeps the lock and shows the failure; kill the shell
with SIGKILL while locked and confirm the compositor stays locked, the shell
restarts, takes the lock back and the correct password unlocks; confirm the
marker is removed; confirm classic still locks with Hyprlock and the existing
shell, login and idle regression drivers pass. Evaluate both architectures.

Not covered by this gate: physical hardware, suspend and resume, multiple
monitors, hot-plugging a display while locked, and the restart rate-limit case.
