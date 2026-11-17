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
- Hyprland gaps, borders, rounding and animation follow the experience through
  a fixed `hyprctl --batch` argument built in the shell; classic runs
  `hyprctl reload`. Reduced motion disables shell and compositor animation.
- Experience and reduced motion are session state. The strict v1 preferences
  document is unchanged and no migration exists.

Pinned versions observed in the locked Nixpkgs: Quickshell 0.3.0, Hyprland 0.55.4.

## Evidence

Job `519976b0ec7442db9fd5aec5453f12f3` passed, exit 0:
`2026-11-17T02:24:00+00:00` through `2026-11-17T02:32:06+00:00`. VM script
311.03 seconds. Snapshot
`24eba400b746d0590d6bb591b6813432bf3ab4e12478b020bd66cb0810911af1`, base Git
revision `9806458` with uncommitted changes. It supersedes jobs
`6f400d89e28b4f83bf0cde51f2365689` (first slice) and
`b1b4a3e603e74143a6783f3fe3ef5839` (launchers, notifications, media).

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
that called `loginctl lock-session` without a login session.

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
15. No QML load, reference or type errors in the shell journal.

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
| classic | 0 | 192 | 304512 |
| quiet | 0 | 401 | 366908 |
| studio | 0 | 775 | 358184 |
| studio, reduced motion | 0 | 189 | 367472 |

These are software-rendered process ticks from one run, not frame times, and
say nothing about a GPU or a high-refresh display. Idle cost is at the floor in
every experience. Studio's animated open/close costs about four times classic
in this renderer. The first slice measured 196, 420, 815 and 191 active ticks,
so the added surfaces did not change the controls transition cost. Resident
memory in Quiet and Studio rose by roughly 30 MiB with the added surfaces. No budget is set from a single run.

## Original framebuffer captures

23 1280x800 PNGs, copied byte-for-byte from the passing job and
reviewed visually. Stills only; transition smoothness was not observed.

| Capture | SHA-256 |
|---|---|
| [Classic controls](screenshots/2026-11-16/experience/01-classic-controls.png) | `98504d5394d32aa1889b723285726687ab93ac70a7bb9978bd4acf895a1ce837` |
| [Classic desktop](screenshots/2026-11-16/experience/01-classic-desktop.png) | `54de0cb0f2208d4ccae018f8ba85f3a9838d328ddae3c4d3cdc025a91a4f904d` |
| [Quiet controls](screenshots/2026-11-16/experience/02-quiet-controls.png) | `8d033e9bfee52051231450cda2a45b209ff82ecc1d3a3736f848f82f7e6edf30` |
| [Quiet desktop](screenshots/2026-11-16/experience/02-quiet-desktop.png) | `53f6efc1d539852090b9a08e616fc93484cbd5c153f55b43d8659abceeb77ea3` |
| [Studio controls](screenshots/2026-11-16/experience/03-studio-controls.png) | `141a400ed8e601fa5b44251bbc7ea1107b275a72dec6506b4d02c3c70b5af212` |
| [Studio desktop](screenshots/2026-11-16/experience/03-studio-desktop.png) | `2d4d7d41790728f66feeaa8873c9c47a338b91e39e264a9e263bd9e05105304f` |
| [Studio controls, reduced motion](screenshots/2026-11-16/experience/04-studio-reduced-motion-controls.png) | `d71b9fbedf6234b4a1b59be57923dbaaa306214eb278a17adaed63c480984550` |
| [Studio launcher](screenshots/2026-11-16/experience/05-studio-launcher.png) | `ce8b8a1272570ec7c08f76feac4f266163b530867e845385f67cc747f0e66bf7` |
| [Studio launcher, filtered](screenshots/2026-11-16/experience/05b-studio-launcher-search.png) | `bbc9115bfd2ac3321ec6dbb9439e793889872a92eb1a06d17b18d4261c6deacd` |
| [Studio dock with Foot](screenshots/2026-11-16/experience/06-studio-dock-window.png) | `44ea138b29032b0416c17551b59489cc176a6cc62e596b6c9c91cdf51b0e6c76` |
| [Quiet with Foot and controls](screenshots/2026-11-16/experience/07-quiet-window.png) | `7bcfa07c4e5ddf70d426ac2cc504120e29c0d7e1325e71a87d5861b6f6a11a69` |
| [Studio toast](screenshots/2026-11-16/experience/08-studio-toast.png) | `60c2c8a6fbb315b0d6c86a4f1f4853a71eb5c8c0ffb5b3fb9358ef7e68f75f37` |
| [Studio event timeline](screenshots/2026-11-16/experience/09-studio-timeline.png) | `10c8e4c42f7a0bad060e85237879a8dd90d7fb25bea31a8ab86e5826251264c5` |
| [Quiet launcher](screenshots/2026-11-16/experience/10-quiet-launcher.png) | `40a7b27885610d3cd6ec9d499a5ee6858a2f48fecde130acb55ac672bdca9c12` |
| [Quiet notifications](screenshots/2026-11-16/experience/11-quiet-notifications.png) | `4729be7e1fe96579047423174c2ce5ee8137aacbd4bd04269332b71cdfcf5053` |
| [Studio media, no player](screenshots/2026-11-16/experience/12-studio-no-player.png) | `17a42f91b287105f2397d7c1f32bff92290045c6e9dd4630d5aa7a86f90cb647` |
| [Studio media playing](screenshots/2026-11-16/experience/13-studio-media.png) | `fdc33d333f08dca03892b840f72dd8af2b1d73d1a2bbdf4c428dea99b5053e97` |
| [Studio media after seek](screenshots/2026-11-16/experience/14-studio-media-seeked.png) | `65237ef4cbe8725550b949467c4003aea38dad92f7e80d2963ec4d51acabb197` |
| [Quiet media](screenshots/2026-11-16/experience/15-quiet-media.png) | `a235941570eaeb9ff3a6beba1dcf0ae862a4cc798174df98d3b89bb8d72cf296` |
| [Studio lock](screenshots/2026-11-16/experience/16-studio-lock.png) | `5c797f497fbf0ffdac702cd0e9cf4f8a3a9c5b1fb509a308b95c0c7b5d3e5312` |
| [Studio lock, wrong password](screenshots/2026-11-16/experience/17-studio-lock-failed.png) | `ee3b88b811d689d70f5e42bc342aff016ccf63d8250a8dccd6a9c6f872317301` |
| [Lock restored after shell crash](screenshots/2026-11-16/experience/18-lock-restored-after-crash.png) | `2b5795f4b0a9990e7d88e9cb6010a05a02d10d291f42a5e3308e26727e2b8a20` |
| [Quiet lock](screenshots/2026-11-16/experience/19-quiet-lock.png) | `91e3d1db5fd883350855bc974c9c72e73a6665a4b478c9deaaf9be213ae80a33` |

## Not implemented or not verified

- Performance Center and Today widget from the mock.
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
