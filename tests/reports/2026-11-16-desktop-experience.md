# Quiet and Studio session experiences in Kiri Shell

Date: 2026-11-16, extended 2026-11-17. Status: instrumented x86_64 UEFI VM test passed. This is a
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

Job `500579331d834d649696a008bfc72f72` passed, exit 0:
`2026-11-17T04:18:39+00:00` through `2026-11-17T04:27:21+00:00`. VM script
321.76 seconds. Snapshot
`693ff06096c8012bb0f9a36797d9de6e6bf6eb644785fb56540e029fdbaf6cd5`, base Git
revision `2fd5b8c` with uncommitted changes. It supersedes the earlier passing
jobs `6f400d89e28b4f83bf0cde51f2365689`, `b1b4a3e603e74143a6783f3fe3ef5839` and
`519976b0ec7442db9fd5aec5453f12f3`.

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
| classic | 2 | 198 | 305696 |
| quiet | 0 | 425 | 417604 |
| studio | 1 | 814 | 427540 |
| studio, reduced motion | 0 | 195 | 428752 |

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

25 1280x800 PNGs, copied byte-for-byte from the passing job and
reviewed visually. Stills only; transition smoothness was not observed.

| Capture | SHA-256 |
|---|---|
| [Classic controls](screenshots/2026-11-16/experience/01-classic-controls.png) | `c0780e66a8e82c9520d85b81c941fc5fab0dd9258f0ccb1b41fbd18d3ed14ed3` |
| [Classic desktop](screenshots/2026-11-16/experience/01-classic-desktop.png) | `649612c75f40354030d59f3e2ec697a0f8b3c306b421110f66b2796f561d0724` |
| [Quiet controls](screenshots/2026-11-16/experience/02-quiet-controls.png) | `c1626cf9e002a88ddd938e08c87b4e4688eaaf01d370b2a55b8e667d0bb40a96` |
| [Quiet desktop](screenshots/2026-11-16/experience/02-quiet-desktop.png) | `a42957abf63f2683d9338d44c1bb64a6447ec55721e128a0b9dc538c4409d4f0` |
| [Studio controls](screenshots/2026-11-16/experience/03-studio-controls.png) | `7ccffa94e06177a55c5f7093e4b273ed05646096dd65ccc37ee3f7c8a7bcb9ed` |
| [Studio desktop](screenshots/2026-11-16/experience/03-studio-desktop.png) | `e9fea9d8c63212a622db2dffe07b8eccb35dd11a861f340d8be5d65fbffdb74d` |
| [Studio controls, reduced motion](screenshots/2026-11-16/experience/04-studio-reduced-motion-controls.png) | `357985e707c9be5c8a4fdda8b008d02bca480d08ee4622c562f4de012c2f14d2` |
| [Studio launcher](screenshots/2026-11-16/experience/05-studio-launcher.png) | `98870a84b5454dac9c91d452c6f7d5bf09b0b87817c9cbb0219ddfe070417351` |
| [Studio launcher, filtered](screenshots/2026-11-16/experience/05b-studio-launcher-search.png) | `2216e063ca1d1e65edf01fd34f8f4cc1a900721470dcd506e12e4b2f48be2533` |
| [Studio dock with Foot](screenshots/2026-11-16/experience/06-studio-dock-window.png) | `9de21635b88e843223ac864bf2cd3fd9c594c17a68d9c1c32e29c91ba82ce826` |
| [Quiet with Foot and controls](screenshots/2026-11-16/experience/07-quiet-window.png) | `758411a25f8a6516e72a85cd0c9b598bed15a43fd80bbbd9aecdbe127413a6d4` |
| [Studio toast](screenshots/2026-11-16/experience/08-studio-toast.png) | `3a80732f17710acb689ec7b07bd62f0c53262b2e25d241ed13f2f7dedbcecd89` |
| [Studio event timeline](screenshots/2026-11-16/experience/09-studio-timeline.png) | `f0a992c158882bd1a47951873686975dcb63fed61333763a37c652ec59a041fd` |
| [Quiet launcher](screenshots/2026-11-16/experience/10-quiet-launcher.png) | `bd5bc13119ab8230ebd90c6886fae79887283b7e18335852f92c5b31f3e34963` |
| [Quiet notifications](screenshots/2026-11-16/experience/11-quiet-notifications.png) | `80dc747044a665fff770d2bb686dbe241f1adfdd377b981720a5617f6f61f343` |
| [Studio media, no player](screenshots/2026-11-16/experience/12-studio-no-player.png) | `d7a3f5df50a2c4a306e561df707a8864ee49ae2027f2dfd69c59e1028391409f` |
| [Studio media playing](screenshots/2026-11-16/experience/13-studio-media.png) | `3275b617938627bdb954ae283aecf34c730ccdf440fc629b6c2102b74d3b7dad` |
| [Studio media after seek](screenshots/2026-11-16/experience/14-studio-media-seeked.png) | `4cbeed4568fad1bfde5ab2b4938b51fbe6d388e6b5407506af0ef9042b570987` |
| [Quiet media](screenshots/2026-11-16/experience/15-quiet-media.png) | `11c6fc09893c9467c3ab371bbd2b64b01a00894bed69d413844d5a01e645b192` |
| [Studio lock](screenshots/2026-11-16/experience/16-studio-lock.png) | `affabc285f592b32885f894150ee41b9a5949f716b28fac5ea4a37d06ee2d878` |
| [Studio lock, wrong password](screenshots/2026-11-16/experience/17-studio-lock-failed.png) | `c15549241409f4d8745589816b12c422aa724bafa6a6cf1d10c8d7109790d102` |
| [Lock restored after shell crash](screenshots/2026-11-16/experience/18-lock-restored-after-crash.png) | `c9c11e9143ea8dc5e010a148ca2d7125bf5c4910f571ce1df2c1f972da52cdb7` |
| [Quiet lock](screenshots/2026-11-16/experience/19-quiet-lock.png) | `7167e4c12b8e8d2995520a922d26389fc27d6cdde9394037a941484218e0ef43` |
| [Studio clock and Today](screenshots/2026-11-16/experience/20-studio-today.png) | `ac9a7b5b92cb4317a6f4380587b72a46e8278a88c2ac38cabe2130977787ea13` |
| [Quiet clock and agenda](screenshots/2026-11-16/experience/21-quiet-today.png) | `770da2b14b78883ee5e8fad1c62317fda16b659b9a42054ccdde16bf2c858ccd` |

## Not implemented or not verified

- Performance Center from the mock. Its backend is milestone M5.
- Calendar events in the Today widget: no source is chosen.
- Tasks: reminders, recurrence, removal from the widget and Kiri Sync conflicts.
- Lock: suspend and resume, several monitors, display hot-plug while locked, the
  shell restart rate limit while locked, and PAM policies beyond a password.
  The pointer stays visible on the lock surface.
- Notification actions, images and urgency; history does not survive a shell restart.
- Media with several players, next/previous, album art, shuffle, repeat and queue.
- Corners of the rounded Studio sheets are not clipped where a header or footer meets them.
- No volume, brightness, Wi-Fi or Bluetooth controls: no backend exists.
- Persistence of the experience and reduced-motion choice.
- Tab traversal inside the Quiet and Studio controls; they are pointer and Escape only.
- Foot, Hyprlock and GTK applications keep the declarative classic palette.
- The Studio wallpaper's gradient renders differently in Qt's SVG renderer than in the browser mock.
- The dock pins a fixed list of three desktop IDs.
- Animation quality, physical GPU, multiple monitors, scaling and ARM.
- Mock fonts are not packaged; the shell uses DejaVu.
