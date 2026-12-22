# Popups reopened while closing ignored the keyboard

Controls, the launcher and notifications stay mapped while their closing
transition runs, but give up keyboard focus at once. Hyprland gives a layer
surface on-demand focus when it is mapped, not when a mapped surface asks for it
again (`CLayerSurface::onMap` and `onCommit` in the pinned source). Reopened in
that window (up to 420 ms in Studio), a popup showed but ignored Escape and
typing until it was closed by an outside click. Reopening now maps the surface
afresh. This explains the intermittent Escape failure in the
[lock report](2026-12-22-classic-lock-field.md).

## Tested

On the x86 runner, from the working tree on top of `03bdb85`:

- Before/after reproduction in Studio, five attempts per popup: Escape was
  ignored 15 of 15 times without the change and 0 of 15 with it (job
  `62c6ef35e78a4654a8f45487e85cecd8`).
- `format`, `evaluation`, `desktop-experience-vm` (now with this case, and
  typing in a reopened launcher), `desktop-shell-vm`, `desktop-preferences-vm`
  and `desktop-welcome-vm` (job `edf8c9704a33423e84429da6897670ea`).

## Parallels ARM64 VM

Installed on 22 December at 15:21 UTC (system generation 6). The installed shell
files contain this change, the shell restarted and loaded without errors, the
saved Quiet choice was kept, and no system or user service had failed.

The user then reported that Escape closes a quickly reopened launcher there. The
VM was set to Studio at the time, and the shell logged no errors.

## Not tested

- Controls and notifications reopened by hand on the Parallels ARM64 VM, and a
  reboot of that VM.
- Quiet's shorter transition; it uses the same code.
- How the transition looks when reopened: it restarts on a new surface, which
  may show a brief flicker.
