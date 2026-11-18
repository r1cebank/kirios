# Quiet and Studio session experiences in Kiri Shell

Date: 2026-11-16, extended 2026-11-17 and 2026-11-18. Status: instrumented x86_64 UEFI VM test passed. This is a
development slice of the [Quiet and Studio design](../../docs/design/prototypes/quiet-studio-v2/README.md),
not acceptance of the visual direction, and not a fresh-ISO or hardware gate.

## What was built

- Three session experiences in Kiri Shell: `classic` (unchanged development
  style, still the default), `quiet` and `studio`. Palettes, radius and motion
  budget come from `desktop/theme/tokens.json` (`experiences`).
- Per-experience bar ([ExperienceBar.qml](../../desktop/quickshell/ui/ExperienceBar.qml)),
  dock or rail ([ExperienceDock.qml](../../desktop/quickshell/ui/ExperienceDock.qml)),
  controls ([ControlsPanel.qml](../../desktop/quickshell/ui/ControlsPanel.qml)),
  mode transition ([ModeWipe.qml](../../desktop/quickshell/ui/ModeWipe.qml)) and
  background. Workspaces, window title and running/focused apps are read from
  Hyprland; launching stays on `uwsm app`.
- Themed launchers ([ThemedLauncher.qml](../../desktop/quickshell/ui/ThemedLauncher.qml)):
  Quiet's index grid with a category column, Studio's arrangement of foldable
  category tracks with a Pinned track. Categories come from each desktop entry.
- Notifications ([Notifications.qml](../../desktop/quickshell/ui/Notifications.qml)):
  the shell owns `org.freedesktop.Notifications`, shows a toast and keeps
  history; plain rows in Quiet, notes on source tracks over the last hour in
  Studio. This service is active in classic too, where only the toast shows.
- Media ([MediaWidget.qml](../../desktop/quickshell/ui/MediaWidget.qml)): a
  bottom-layer card bound to the active MPRIS player, with a no-player state.
  Studio's piano roll is a pattern seeded from the title and is the seek bar.
- Session lock ([SessionLock.qml](../../desktop/quickshell/ui/SessionLock.qml),
  [ADR 0024](../../docs/adr/0024-shell-drawn-session-lock.md)): Quiet and Studio
  lock through the compositor's session-lock protocol with PAM service
  `kirios-lock`. One helper serves logind, idle and suspend and falls back to
  Hyprlock, which still draws the classic lock.
- Tasks and Today ([TodayWidget.qml](../../desktop/quickshell/ui/TodayWidget.qml),
  [tasks](../../docs/implementation/tasks.md), [ADR 0025](../../docs/adr/0025-personal-task-store.md)):
  `kirictl tasks` owns a private JSON Lines file; a bottom-layer widget shows the
  clock and today's tasks. Studio draws 08 to 22 with a task lane, Quiet an
  agenda. There is no calendar source and the widget says so.
- Hyprland gaps, borders, rounding and animation follow the experience through
  a fixed `hyprctl --batch` argument built in the shell; classic runs
  `hyprctl reload`. Reduced motion disables shell and compositor animation.
- Experience and reduced motion are session state. The strict v1 preferences
  document is unchanged and no migration exists.

Pinned versions observed in the locked Nixpkgs: Quickshell 0.3.0, Hyprland 0.55.4.

## Evidence

Job `28b980befb99414a8d3511ac9c2222d8` passed, exit 0:
`2026-11-18T16:23:27+00:00` through `2026-11-18T16:33:58+00:00`. VM script
332.66 seconds. Snapshot
`f4fd0faa8be2c188d95eb07415a39b14014989d532ddbd798b2e64e51a82555c`, base Git
revision `51dcb6b` on `main` with uncommitted changes. It supersedes the
earlier passing jobs, the last of which was `e6e8d1b049cc4359a2984b11b5ee2491`.

```sh
nix --extra-experimental-features 'nix-command flakes' build \
  --no-write-lock-file --no-link --print-out-paths -L --max-jobs 1 --cores 4 \
  path:.#checks.x86_64-linux.format \
  path:.#checks.x86_64-linux.desktop-experience-vm
```

Earlier runs of this check failed and were fixed: a test coordinate (the Quiet
rail reserves 40 units, so the bar begins at x=40), a rail margin that left an
empty corner, a nondeterministic expectation in the rapid open/close step, and
a real defect where reduced motion did not disable compositor animation
because a dependent binding had not yet updated. One later run passed its
assertions while two views were visibly wrong in the captures: Studio's
launcher opened scrolled past its first tracks, and the timeline drew no notes
because a property named `head` was shadowed by an item id. Both were found
only by looking at the screenshots and are fixed. The first lock run passed
every lock step up to the classic fallback and then failed on a test command
that called `loginctl lock-session` without a login session. The first task
run found a real defect: a task added from the CLI did not appear in the shell,
because the file watcher had been created before the file existed. The watcher
is now armed only once the file is reported present.

Observed by [the test](../vm/desktop-experience.py) in the real guest:

1. The session starts in classic with no motion; an unknown experience name is refused.
2. Each experience maps only its own layer surfaces and sets compositor rounding (6, 0, 14) and animation (off, on, on) with no Hyprland configuration errors.
3. Pointer clicks on bar workspace cells switch real workspaces in Quiet and Studio.
4. The bar button and Escape open and close the controls in all three; the overlay stays mapped through the closing transition and unmaps afterwards.
5. Rapidly reversed Studio transitions leave logical state and the mapped surface consistent, and the panel still closes.
6. Reduced motion gives zero shell motion and turns compositor animation off, then back on.
7. Studio dock: the launcher pad opens the launcher; the Foot pad starts Foot through UWSM; the rail reports it running and focused.
8. A Studio lane click switches to Quiet and a Quiet cell click switches back, through the mode transition.
9. Studio uses its fixed accent while the stored accent preference stays `blue`; preference bytes are unchanged.
10. A shell restart returns to classic and keeps the compositor session.
11. Studio's launcher selects the first pinned clip, moves by Right and Down, and filters to Firefox when typed; Quiet's launcher starts Thunar from a typed query through UWSM.
12. Two real D-Bus notifications are received: a toast appears, the count rises, Delete dismisses the selected Studio note and Quiet's Clear all empties the list by pointer.
13. With mpv and its MPRIS plugin playing generated silence, the media widget reports title, length and advancing position; the piano roll seeks, the round button pauses and resumes, Quiet's card pauses, and stopping mpv returns the no-player state. mpv is test instrumentation; the product image ships no player.
14. Session lock: Studio's bar button locks through logind, the idle daemon and the helper; the compositor reports locked, the shell reports a secure lock, Hyprlock is not running and the marker exists. A wrong password keeps the lock and reports failure. SIGKILL of the shell while locked leaves the compositor locked; the service restarts, takes the lock back in the classic palette, and the real password unlocks and removes the marker. In classic the helper starts Hyprlock. Quiet locks and unlocks the same way as Studio.
15. Tasks: a task typed into Studio's Today field is saved through `kirictl` as a private regular file with a 21:00 due time; one added from the CLI appears in the shell through the watcher; a shell-like title is stored as text and runs nothing; the lane keyframe completes a task by pointer; tasks survive the shell restart; Quiet's agenda completes one by pointer and adds one from its field.
16. No QML load, reference or type errors in the shell journal.

## Layout and visual pass, 2026-11-18

The user asked for safe areas, padding and spacing to be checked. Captures were
inspected at 2x on edges, corners and gaps, and the test now reads geometry
from the compositor instead of trusting screenshots alone.

Fixed:

- Icons kept a stale colour when only their colour changed: the Quiet rail's
  launcher icon was drawn in the background colour and the selected clip in
  Studio's launcher had no visible icon. `Glyph` now rebuilds its shape on a
  colour change.
- Headers and footers covered the rounded corners and outline of Studio's
  launcher, mixer, timeline and Today card. They take per-corner radii and the
  outline is drawn last.
- The Studio wallpaper's hair clips sat half under the bar, and after a first
  correction collided with the clock and media card. They now sit between the
  bar and the widgets.
- Quiet and Studio controls listed clock, panel-position and desktop-label
  settings that only affect classic. Those rows are removed; every remaining
  row changes something.
- The classic desktop label showed behind windows in the new experiences. It
  is classic-only now.
- The media card and Today widget share one top line (120) and equal side
  insets (72 in Studio; 80 inside the rail and screen edge in Quiet). Quiet's
  media card, toast, controls and rail surface are sized on the 40-unit grid.
- The launcher is capped at the screen width less a 24-unit margin each side,
  and the media card hides on screens narrower than 1100 units.
- Foot has 14x12 padding and uses `[colors-dark]`, which removes two
  deprecation lines from every terminal. The pointer is hidden on the lock.

Asserted by the test from `hyprctl` geometry at 1280x800:

- every layer surface lies inside the screen;
- the Today and media widgets do not overlap, share their top line and have
  equal side insets;
- in Quiet the bar, rail, Today and media surfaces are all multiples of 40;
- in Studio the dock is centred, touches the bottom edge and the widgets end
  above it;
- a tiled Foot window settles to the exact safe area: in Studio a 12-unit gap
  from the screen, bar and dock; in Quiet, after a pointer-driven switch, an
  8-unit gap from the rail, bar and screen edges.

One capture in an earlier run showed a window about 40 units short of the right
edge just after switching to Quiet. The settle assertion passes, so that frame
was mid-relayout. Two runs in this pass failed on test expectations, not on the
shell: an Escape sent before a freshly mapped panel had keyboard focus, and
window boxes expected outside the 2-unit border that Hyprland excludes.

Not checked: any resolution other than 1280x800, display scaling, text that
overflows at larger font sizes, and translated strings.

## Terminal palettes, 2026-11-18

Foot 1.27.0 has two palettes, `[colors-dark]` and `[colors-light]`, switched
live by SIGUSR1 and SIGUSR2. Both are generated from
`experiences.<name>.terminal` in `desktop/theme/tokens.json`: light is Quiet's,
dark is Studio's. Kiri Shell sends the signal with a fixed `pkill` argument
vector when the experience changes, when it starts, and when a Foot window
appears while Quiet is active.

Observed by reading framebuffer pixels with `grim` in the guest: a running
terminal is `#142025` in Studio, turns `#f3f5f6` after a pointer-driven switch
to Quiet and back to `#142025` on return; a terminal opened while already in
Quiet ends up `#f3f5f6`. The contract test requires 7:1 for body text and 3:1
for the seven ANSI colours and their bright variants on each background.

Consequences and limits:

- Classic no longer has its own terminal colours. With only two palettes it
  shares Studio's dark one, so the classic terminal is graphite, not the
  earlier `#1e1e2e`.
- A terminal opened in Quiet starts in the dark palette and switches when its
  window is seen. How visible that flash is was not observed.
- The signal goes to every Foot process of the user, including ones a user
  switched by hand with Foot's own key bindings.
- Only Foot follows the experience. GTK and Qt applications, and Hyprlock in
  classic, keep their declarative colours.

## Pointer and terminal cursor, 2026-11-18

Two XCursor themes, `Kiri-Quiet` and `Kiri-Studio`, are built from original
CC0 artwork in `desktop/cursors/`: an arrow and a text I-beam at 24, 32, 48 and
64 pixels. Every other shape is a symbolic link into Bibata (Modern Classic
for Quiet, Modern Ice for Studio), which also serves classic. The themes do not
use `Inherits`, because the pinned Hyprland loads a theme and its parents in
path order and keeps the first copy of each shape, which let the base theme
replace the drawings. Foot's block cursor takes each experience's accent.

The pointer took nine VM runs to qualify. What was ruled out, in order: the
compositor's search path (it includes the per-user profile where the themes
are installed); Qt drawing its own pointer (a Wayland trace showed the shell
binds `wp_cursor_shape_manager_v1` and sends only named shapes, 73 of them,
with no cursor surfaces); and the theme contents (the compositor's debug log
shows `Kiri-Studio` loaded from the profile with its `default` shape). The
cause is in Hyprland 0.55.4's renderer: `setCursorFromName` returns early
when the requested name equals the last one, and `hyprctl setcursor` does not
clear that. The shell always asks for `default`, so the previous theme's image
stayed. It looked fixed after a shell restart only because other names were
requested in between.

The shell now sends `setcursor` and `cursor:invisible true` in one batch, and
`cursor:invisible false` 700 ms later. Hyprland re-evaluates visibility on a
500 ms tick and, on showing the cursor again, re-applies the last cursor with
`force`, which reads the new theme. The pointer disappears for under a second
during a mode switch. If the shell dies inside that window the pointer stays
hidden until the restarted shell's own start-up refresh, or a configuration
reload, shows it.

Observed from framebuffer pixels with the pointer composited: Studio's teal
arrow over the desktop from login; Quiet's ink arrow at the exact spot where
the pointer clicked the mode switch, without moving it; Quiet's ink arrow over
the desktop; `cursor:invisible` back to 0; Studio's teal and Quiet's cobalt
block cursor in Foot.

Not covered: applications that draw their own pointer surface (they keep
their own theme), GTK and Qt applications started before a switch, pointer
sizes other than 24, and whether the brief hide is noticeable to a user.

## Regression

Job `e701c757cc4144a9b4e78b03dfb18945` passed, exit 0, on the same snapshot
(as did `b7b80713b641414eb7928c4a313a5920` for the first slice):
`nix flake check --all-systems --no-build`, then the `format`,
`install-plan-contracts`, `desktop-shell-vm`, `desktop-preferences-vm` and
`desktop-welcome-vm` checks. These drive classic by fixed pointer coordinates
and exact accent colours, so they show the default style is unchanged. The
contracts check includes the new contrast test over both experience palettes.
The fresh-ISO desktop installation gate was not re-run.

After the session-lock change, job `4c575b4d8ce743eeb0e1db32478a59f4` passed,
exit 0, `2026-11-17T02:59:04+00:00` through `2026-11-17T03:52:53+00:00`, snapshot
`6360d6e1f6b0b9d3f664afb04d9b5e93d0579f52a022b9ff1d5b58246b4651f7` at Git revision
`820cfa5`: `nix flake check --all-systems --no-build`, then `format`,
`install-plan-contracts`, `desktop-vm` (including the five-minute idle lock),
`desktop-login-vm`, `desktop-shell-vm`, `desktop-preferences-vm`,
`desktop-welcome-vm` and `desktop-experience-vm`. The classic Hyprlock path
now runs through the lock helper in all of them.

After the pointer themes, job `54064f9148b34cd4a1ee05d749e21537` passed,
exit 0, on snapshot
`f4fd0faa8be2c188d95eb07415a39b14014989d532ddbd798b2e64e51a82555c`:
`nix flake check --all-systems --no-build`, then `format`, `desktop-vm`,
`desktop-login-vm`, `desktop-shell-vm`, `desktop-preferences-vm` and
`desktop-welcome-vm`. The contracts check ran with the experience job above.

After the terminal palettes, job `13883b7c1a3e48b0bbe1488220263226` passed,
exit 0, on snapshot
`a46f9ceb1646750cbaeb1421f883492bd40f4ece7256075b7b14d34b47f98d21`:
`nix flake check --all-systems --no-build`, then `format`, `desktop-vm`,
`desktop-login-vm`, `desktop-shell-vm`, `desktop-preferences-vm` and
`desktop-welcome-vm`. The contracts check ran with the experience job above.

After the layout and visual pass, job `f59821cf770f49edb755c1dfc648c0ef`
passed, exit 0, on snapshot
`ddb826dd2a19520c94ad50af93732f347f20a5bc9f2189da4aba08289d5a69b8`:
`nix flake check --all-systems --no-build`, then `format`,
`install-plan-contracts`, `desktop-vm`, `desktop-login-vm`, `desktop-shell-vm`,
`desktop-preferences-vm` and `desktop-welcome-vm`. The installer ISO checks and
`installer-desktop` were not re-run for this pass; the Foot padding change is
in the desktop Home Manager module, which those images also build from.

After the task store and Today widget, job
`ffa357b23c344d8ebb89db614a1a3417` passed, exit 0,
`2026-11-17T04:28:34+00:00` through `2026-11-17T05:38:24+00:00`, on snapshot
`693ff06096c8012bb0f9a36797d9de6e6bf6eb644785fb56540e029fdbaf6cd5`:
`nix flake check --all-systems --no-build`, then every x86_64 check except
`installer-desktop`. That is `evaluation`, `format`, `workflow`,
`install-plan-contracts`, `foundation-vm`, the six installer ISO checks
(preflight, plan, format, install, failures, rescue) and the six desktop VM
checks (desktop, login, shell, preferences, Welcome, experience). The Rust
package build in those closures runs `cargo test`, which includes the task
store and CLI tests. The result was read a day after the job finished because
the runner was unreachable from the Mac in between.

Not run: `installer-desktop`, the fresh-ISO desktop installation gate.

An earlier attempt, job `454f8170a5c94932aa3f94c90ea44786`, stopped with
`No space left on device`: the runner's root filesystem was 98% full. With the
user's approval, `nix store gc` removed 22109 unreferenced store paths and
freed 298.4 GiB. Outputs that earlier reports cite by store path, including
accepted installer ISOs, are no longer realized on the runner and would have
to be rebuilt from their recorded sources.

## Shell process cost

Process CPU ticks (100 per second) for the Quickshell process under
virtio/llvmpipe at 1280x800: six seconds idle, then six real open/close cycles
of the controls. [Raw evidence](evidence/2026-11-16-desktop-experience.json).

| Experience | Idle ticks / 6 s | Active ticks / 6 cycles | RSS KiB |
|---|---:|---:|---:|
| classic | 1 | 197 | 303492 |
| quiet | 0 | 361 | 412280 |
| studio | 1 | 753 | 423148 |
| studio, reduced motion | 1 | 179 | 435000 |

These are software-rendered process ticks from one run, not frame times, and
say nothing about a GPU or a high-refresh display. Idle cost is at the floor in
every experience. Studio's animated open/close costs about four times classic
in this renderer. The first slice measured 196, 420, 815 and 191 active ticks,
so the added surfaces did not change the controls transition cost. Resident
memory is the figure that moved: Quiet and Studio were about 322 to 327 MiB in
the first slice, about 353 to 361 MiB with launchers, notifications and media,
and are about 408 to 419 MiB with the lock and Today widget. Classic stayed
near 300 MiB. Each added layer surface carries its own software-rendered
buffers here; this needs measuring on a GPU before any conclusion. No budget is set from a single run.

## Original framebuffer captures

28 1280x800 PNGs, copied byte-for-byte from the passing job and
reviewed visually. Stills only; transition smoothness was not observed.

| Capture | SHA-256 |
|---|---|
| [Classic controls](screenshots/2026-11-16/experience/01-classic-controls.png) | `077f2cbeeb77b35c6db8701d159ce79c0f5c566519e241bdd40529865372d2a8` |
| [Classic desktop](screenshots/2026-11-16/experience/01-classic-desktop.png) | `c54f9ae141c581f9901fa5833e624346a1ff2fe3e1cba9e76dc5fbd6cf62e020` |
| [Quiet controls](screenshots/2026-11-16/experience/02-quiet-controls.png) | `9bea06da3d62ca0841ba776b70d69d13269986ef83869a3cde8a24583dfbc071` |
| [Quiet desktop](screenshots/2026-11-16/experience/02-quiet-desktop.png) | `8e9284508202f510012c6528ebfadbbd49069f2c7851817cb796237297e04e72` |
| [Studio controls](screenshots/2026-11-16/experience/03-studio-controls.png) | `4c8f355a6ee9d5375aff28509320d5afaa29481947c7ed273023efa96d7e0c69` |
| [Studio desktop](screenshots/2026-11-16/experience/03-studio-desktop.png) | `888e3bd45160557f65ae6a42da65f7bc3da2b79414486d7c9729d81df0734cdc` |
| [Studio controls, reduced motion](screenshots/2026-11-16/experience/04-studio-reduced-motion-controls.png) | `6682d7d856810303f88f387e6a34d9514fbb2211ab4d19aca38fb548597751ef` |
| [Studio launcher](screenshots/2026-11-16/experience/05-studio-launcher.png) | `f987c5e5a69907c8f8a81394e80455b00100775e2d3b77598779451e05b9de58` |
| [Studio launcher, filtered](screenshots/2026-11-16/experience/05b-studio-launcher-search.png) | `843abe922d9ed69d2fcec556e1e68a06105fe65ddf04b7ef4eac4c8d0f5ee1d4` |
| [Studio dock with Foot](screenshots/2026-11-16/experience/06-studio-dock-window.png) | `3d0a6024bb20d27ef2eb5c3086ba98bfc3e4fb94b1a5e2674208e1657e712169` |
| [Quiet with Foot and controls](screenshots/2026-11-16/experience/07-quiet-window.png) | `1b5a26f4d6535e5b6a25af7d422a5cd3f578638000b1c6c0537bfb6f6c77425b` |
| [Studio toast](screenshots/2026-11-16/experience/08-studio-toast.png) | `45f21316cfe89472c592d20b5133f6f2a8f9fbbe0c4001c33cdc43c54c3399bf` |
| [Studio event timeline](screenshots/2026-11-16/experience/09-studio-timeline.png) | `1e1036ca05cd779ce89e083be1bcc9dc0bc78fb7b9bcf3dfc73c2449aa429409` |
| [Quiet launcher](screenshots/2026-11-16/experience/10-quiet-launcher.png) | `4af427c200c2ea11721f253a1b105e926eb53837c78d56e5238c21e9f1ac8fe6` |
| [Quiet notifications](screenshots/2026-11-16/experience/11-quiet-notifications.png) | `fa66dec2877a62907e1d956e482f07b8e7d6199555780396ac311b8c60e62fbb` |
| [Studio media, no player](screenshots/2026-11-16/experience/12-studio-no-player.png) | `bb46070cbe3873ca50f96bb4a0d9726dcdb10a2ffa07f54130b5efcfbefc335f` |
| [Studio pointer on the desktop](screenshots/2026-11-16/experience/12b-studio-pointer.png) | `bb46070cbe3873ca50f96bb4a0d9726dcdb10a2ffa07f54130b5efcfbefc335f` |
| [Studio media playing](screenshots/2026-11-16/experience/13-studio-media.png) | `0ae9525769762ac0688972dd3748a7841ecb237c40c1df8079639e19301ff4fe` |
| [Studio media after seek](screenshots/2026-11-16/experience/14-studio-media-seeked.png) | `be46490385606e2ca248e92019475239b8d89404197d1002e17b9f9fc1244041` |
| [Quiet media](screenshots/2026-11-16/experience/15-quiet-media.png) | `ac62fc710f9e4e9abb9642e64eb306cbeef03b1c9712085b2f628fa183fda7f7` |
| [Quiet pointer on the desktop](screenshots/2026-11-16/experience/15b-quiet-pointer.png) | `3582ce0638ce5cc53f7aaf3e414cbee69187f077038bdfe20c71f0dae46825e7` |
| [Studio lock](screenshots/2026-11-16/experience/16-studio-lock.png) | `b9aeb313f21060e7661b6fb2ea410c2cf82af4e28534f8a3e69a7e25081f9fe9` |
| [Studio lock, wrong password](screenshots/2026-11-16/experience/17-studio-lock-failed.png) | `c7a57d14f2a161801b83b7467f0384da51850d595622fe52f8fadffdf5f2f000` |
| [Lock restored after shell crash](screenshots/2026-11-16/experience/18-lock-restored-after-crash.png) | `948b757706d6b5f6cca74a54bfbbf573703e1dab0c9c0376ac61a8d12e44251a` |
| [Quiet lock](screenshots/2026-11-16/experience/19-quiet-lock.png) | `e381e74f004462d793a0a5cdeda3a9c206bcf0254a4ae4cbf0c403520dc80757` |
| [Studio clock and Today](screenshots/2026-11-16/experience/20-studio-today.png) | `1a8a70fc5a1a4e1fb4e07d33286bdd17ee262e188b77ec4fc058dbb5014a6f62` |
| [Quiet clock and agenda](screenshots/2026-11-16/experience/21-quiet-today.png) | `640ab826467949860d64cde278b16d2ce70d340ce2cd9ef86bc2fdbcc4d33652` |
| [Quiet terminal, opened in Quiet](screenshots/2026-11-16/experience/22-quiet-terminal.png) | `30ce2ec4cba2e5088cee25ebff12f70cfc9b90cd302c39d94e3cf4b84c90a3bc` |

## Not implemented or not verified

- Performance Center from the mock. Its backend is milestone M5.
- Calendar events in the Today widget: no source is chosen.
- Tasks: reminders, recurrence, removal from the widget and Kiri Sync conflicts.
- Lock: suspend and resume, several monitors, display hot-plug while locked, the
  shell restart rate limit while locked, and PAM policies beyond a password.
  The pointer stays visible on the lock surface.
- Notification actions, images and urgency; history does not survive a shell restart.
- Media with several players, next/previous, album art, shuffle, repeat and queue.
- No volume, brightness, Wi-Fi or Bluetooth controls: no backend exists.
- Persistence of the experience and reduced-motion choice.
- Tab traversal inside the Quiet and Studio controls; they are pointer and Escape only.
- GTK and Qt applications keep their own colours in every experience; Hyprlock keeps the classic palette.
- The Studio wallpaper's gradient renders differently in Qt's SVG renderer than in the browser mock.
- The dock pins a fixed list of three desktop IDs.
- Animation quality, physical GPU, multiple monitors, scaling and ARM.
- Mock fonts are not packaged; the shell uses DejaVu.
