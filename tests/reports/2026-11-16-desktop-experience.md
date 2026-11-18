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

Job `e6e8d1b049cc4359a2984b11b5ee2491` passed, exit 0:
`2026-11-18T13:19:38+00:00` through `2026-11-18T13:29:08+00:00`. VM script
332.13 seconds. Snapshot
`a46f9ceb1646750cbaeb1421f883492bd40f4ece7256075b7b14d34b47f98d21`, base Git
revision `9e06b00` on `main` with uncommitted changes. It supersedes the
earlier passing jobs, the last of which was `4dc348f7394b4e698a39fb4afb6826c5`.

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
| classic | 1 | 210 | 305048 |
| quiet | 0 | 319 | 409332 |
| studio | 2 | 771 | 402620 |
| studio, reduced motion | 0 | 192 | 423408 |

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

26 1280x800 PNGs, copied byte-for-byte from the passing job and
reviewed visually. Stills only; transition smoothness was not observed.

| Capture | SHA-256 |
|---|---|
| [Classic controls](screenshots/2026-11-16/experience/01-classic-controls.png) | `60c83b172b01915339914d7832fca37126e7cfec7d02d1b3aa688c63b53bd17b` |
| [Classic desktop](screenshots/2026-11-16/experience/01-classic-desktop.png) | `290e557afbc6ed23203aee6f93f1cce9cf8e31e6827c8fca7e062f48d5fa5f5f` |
| [Quiet controls](screenshots/2026-11-16/experience/02-quiet-controls.png) | `c5c39164624cc1bfc8bf214591abe3f878a8399a1d68fbb4d8cc3f5596378823` |
| [Quiet desktop](screenshots/2026-11-16/experience/02-quiet-desktop.png) | `dfa0db5ab2a8c003cfe015079a1fc94c48f90653630e4ed9f5c33763910c4bd9` |
| [Studio controls](screenshots/2026-11-16/experience/03-studio-controls.png) | `9d918367769ce2eec8a2cb07e9e9181e0d53ac4aeaf37df499f2744099e4a07a` |
| [Studio desktop](screenshots/2026-11-16/experience/03-studio-desktop.png) | `edf9fb0c0c1a11e8b418fb518e28f2ad1ea46c30150393a304a8b0bbe0485ba3` |
| [Studio controls, reduced motion](screenshots/2026-11-16/experience/04-studio-reduced-motion-controls.png) | `3b9b705cdf16191a28a923685819fce1ba1ec411615d0f43e020a53da1c92b49` |
| [Studio launcher](screenshots/2026-11-16/experience/05-studio-launcher.png) | `213600fd4e3c031283424d18f65a8d2e9d710494328a2519e77b4ba45b9129cc` |
| [Studio launcher, filtered](screenshots/2026-11-16/experience/05b-studio-launcher-search.png) | `c4e4c055dd5a3368d91177499e005496c1806e8892572379a49c79e9e6704e26` |
| [Studio dock with Foot](screenshots/2026-11-16/experience/06-studio-dock-window.png) | `260c162d634c04813c4d1566373a2c72a9babf9b18a7ba1c32fa1f4d5f8687b7` |
| [Quiet with Foot and controls](screenshots/2026-11-16/experience/07-quiet-window.png) | `a09327dfa32e9b0f3d65f7b81889a8dd835ac3e27e5337c03fd5368f772a7fbf` |
| [Studio toast](screenshots/2026-11-16/experience/08-studio-toast.png) | `ab5e541386289879eddd989b516e24bdff1acbd54e5e7bee5d55d3727b23d8dd` |
| [Studio event timeline](screenshots/2026-11-16/experience/09-studio-timeline.png) | `ab5841cf8118a045ec37b312d5f4d1c1811efd1558834cc777c2101d8ef92f5f` |
| [Quiet launcher](screenshots/2026-11-16/experience/10-quiet-launcher.png) | `7159703e393a986aa76cdba59bfe66d1c246bc16f6e3c9533be1b177b82765d3` |
| [Quiet notifications](screenshots/2026-11-16/experience/11-quiet-notifications.png) | `714526914c3150a566555c1b8788a8bc922ca2f0de88594719e346d95da34b9a` |
| [Studio media, no player](screenshots/2026-11-16/experience/12-studio-no-player.png) | `f070fdd85bd381ee0bf0c9e0c48c79627df830562455c90f9196bbf83c3beb49` |
| [Studio media playing](screenshots/2026-11-16/experience/13-studio-media.png) | `0d23318882809847fac99d217e3c6e885a006706e3de327a719953ad4bc14878` |
| [Studio media after seek](screenshots/2026-11-16/experience/14-studio-media-seeked.png) | `54d83e9d7301d278c789914741791c0978b59502ab6c70ca2ed6503284925503` |
| [Quiet media](screenshots/2026-11-16/experience/15-quiet-media.png) | `da2d9a7ec195476bc7a21ce970dc1a9ad7cafa2a32aeac4c4e831166285c5aa0` |
| [Studio lock](screenshots/2026-11-16/experience/16-studio-lock.png) | `d27bccb843cd1080cc83433389c3a7222f8d947c90c992568e116fbb9b53f7de` |
| [Studio lock, wrong password](screenshots/2026-11-16/experience/17-studio-lock-failed.png) | `f1e11260282666165024145060b3632ad8ce7d761ea96962dfbe75b4c55904be` |
| [Lock restored after shell crash](screenshots/2026-11-16/experience/18-lock-restored-after-crash.png) | `d367b7db539a1c365496654e09080c013adf8dce9de2f17efa73cd5ea4643ca4` |
| [Quiet lock](screenshots/2026-11-16/experience/19-quiet-lock.png) | `13fa066aeca7f4f7fa8a225a792b3c3da33c988d886024d19b9777576411d6c9` |
| [Studio clock and Today](screenshots/2026-11-16/experience/20-studio-today.png) | `b12a968ab2e9a43dba7a78830f44a7b6b1713284bd5c1f5e044f1c02ce671c9f` |
| [Quiet clock and agenda](screenshots/2026-11-16/experience/21-quiet-today.png) | `9f86790f6946aeffbef2f05383730f395beea5ea1662aa80e4a3ff172d8ecb75` |
| [Quiet terminal, opened in Quiet](screenshots/2026-11-16/experience/22-quiet-terminal.png) | `b8d9b135360d8bac7dfe8dcdb3b8dd3de02d4fa32fdf320c54869c799e20a72c` |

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
