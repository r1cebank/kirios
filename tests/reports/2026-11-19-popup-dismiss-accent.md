# Popups close on an outside click; Quiet follows its accent

Run: November 19, 2026, UTC. Status: **passed** in the instrumented x86_64 test
VM. Reported from the Parallels developer install: the controls and the app
launchers closed only with Escape, and changing Quiet's accent showed almost no
change.

## Cause

- While a layer surface holds exclusive keyboard focus, the pinned Hyprland
  sends every pointer event to that surface (`InputManager.cpp`, "forced above
  all"). Every popup asked for exclusive focus, so a click outside it reached
  nothing else. A Hyprland focus grab and a click-catching surface both failed
  for this reason until focus changed.
- Quiet drew every active and selected state in its ink colour. Its accent
  changed only the small active-workspace mark.

## Change

- `OutsideClose.qml`: while a popup is open, a transparent surface covers each
  screen on the top layer, above windows, the bar and the dock, and below the
  popups on the overlay layer. A press on it closes the popup and is not passed
  on. It never takes keyboard focus.
- The controls, both themed launchers, Quiet's notification list and Classic's
  appearance and launcher panels use it. They now ask for on-demand keyboard
  focus. Hyprland still focuses an on-demand layer when it maps, so Escape and
  typing keep working. Welcome keeps exclusive focus.
- Quiet uses its accent for the active workspace, the open Controls and Alerts
  items, the selected control and launcher entry, and the focused window's
  border. The border is reapplied when the accent changes. The accent options
  show a colour swatch.

## Tested

On the x86 runner, from the working tree on top of `71ba8fa`. First
`nix-collect-garbage` freed 298.6 GiB, because a previous run had stopped on a
full disk.

```sh
nix build --no-write-lock-file -L --keep-going --max-jobs 3 --cores 4 --no-link \
  path:.#checks.x86_64-linux.format \
  path:.#checks.x86_64-linux.desktop-experience-vm \
  path:.#checks.x86_64-linux.desktop-shell-vm \
  path:.#checks.x86_64-linux.desktop-preferences-vm
```

The format, experience and preferences checks passed. The shell check failed
once at its logout assertion: the portal had already finished starting when the
session ended, so no start was cancelled. That is a timing race the change does
not touch. The same check passed in the previous run, and it passed on a
separate rerun of `desktop-shell-vm` with an unchanged source tree.

New assertions in `tests/vm/desktop-experience.py`, using real pointer clicks:

- A click on empty desktop closes the controls in Classic, Quiet and Studio, and
  afterwards no live click-catching surface is left.
- A click outside closes the Studio launcher (opened from the dock), the Quiet
  launcher (the click lands on a tiled terminal) and Quiet's notification list.
- In Quiet, choosing teal turns the active-workspace cell and the selected
  control teal, and `general:col.active_border` contains the teal hex. Blue is
  then restored.

Evidence: [evidence JSON](evidence/2026-11-19-popup-dismiss-accent.json) and
the [teal accent screenshot](screenshots/2026-11-19/popups/23-quiet-teal-accent.png).

## Limits

- The first click outside only closes the popup and does not reach the window
  or button under it, as with a menu.
- Not yet checked by hand on the Parallels ARM install.
- The shell check's logout race is still there.

## Follow-up: the lock entrance from the mock

The Studio lock art is split into parts (`assets/lock-studio-*.svg`), so it can
play the v2 mock's `.lock.anim` timeline:

- everything fades in over 350 ms;
- the tails fall 90 px over 800 ms;
- the headband draws over 800 ms from 150 ms;
- the ear pads pop from 30 % from 450 ms;
- the tie drops 40 px from 500 ms;
- the time and date fade in from 300 ms.

It also gains the mock's radial glow, the magenta weekday, the ring around the
password field and a single shake of the failure pill. Quiet's time is 240 px
with two ink squares for the colon, laid out to the mock's measured boxes. Only
the drawing fades; the lock surface is opaque from its first frame. Reduced
motion starts at the final frame.

`desktop-experience-vm` and `desktop-preferences-vm` passed. The settled frames
are in [Studio](screenshots/2026-11-19/popups/16-studio-lock.png) and
[Quiet](screenshots/2026-11-19/popups/19-quiet-lock.png). The test does not
capture the frames between: the entrance timing was not checked by an
assertion.
