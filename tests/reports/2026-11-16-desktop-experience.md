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
- Hyprland gaps, borders, rounding and animation follow the experience through
  a fixed `hyprctl --batch` argument built in the shell; classic runs
  `hyprctl reload`. Reduced motion disables shell and compositor animation.
- Experience and reduced motion are session state. The strict v1 preferences
  document is unchanged and no migration exists.

Pinned versions observed in the locked Nixpkgs: Quickshell 0.3.0, Hyprland 0.55.4.

## Evidence

Job `b1b4a3e603e74143a6783f3fe3ef5839` passed, exit 0:
`2026-11-17T01:18:12+00:00` through `2026-11-17T01:25:51+00:00`. VM script
285.05 seconds. Snapshot
`9ece3da6cd14b8ad91dfe7b3275070dee0acb175184045818295bf7dc47ca000`, base Git
revision `9eaa5fb` with uncommitted changes. It supersedes job
`6f400d89e28b4f83bf0cde51f2365689` (2026-11-16), which passed the first slice.

```sh
nix --extra-experimental-features 'nix-command flakes' build \
  --no-write-lock-file --no-link --print-out-paths -L --max-jobs 1 --cores 4 \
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
only by looking at the screenshots and are fixed.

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
10. Hyprlock with PAM unlock works from Studio's bar. A shell restart returns to classic and keeps the compositor session.
11. Studio's launcher selects the first pinned clip, moves by Right and Down, and filters to Firefox when typed; Quiet's launcher starts Thunar from a typed query through UWSM.
12. Two real D-Bus notifications are received: a toast appears, the count rises, Delete dismisses the selected Studio note and Quiet's Clear all empties the list by pointer.
13. With mpv and its MPRIS plugin playing generated silence, the media widget reports title, length and advancing position; the piano roll seeks, the round button pauses and resumes, Quiet's card pauses, and stopping mpv returns the no-player state. mpv is test instrumentation; the product image ships no player.
14. No QML load, reference or type errors in the shell journal.

## Regression

Job `e701c757cc4144a9b4e78b03dfb18945` passed, exit 0, on the same snapshot
(as did `b7b80713b641414eb7928c4a313a5920` for the first slice):
`nix flake check --all-systems --no-build`, then the `format`,
`install-plan-contracts`, `desktop-shell-vm`, `desktop-preferences-vm` and
`desktop-welcome-vm` checks. These drive classic by fixed pointer coordinates
and exact accent colours, so they show the default style is unchanged. The
contracts check includes the new contrast test over both experience palettes.
The fresh-ISO desktop installation gate was not re-run.

## Shell process cost

Process CPU ticks (100 per second) for the Quickshell process under
virtio/llvmpipe at 1280x800: six seconds idle, then six real open/close cycles
of the controls. [Raw evidence](evidence/2026-11-16-desktop-experience.json).

| Experience | Idle ticks / 6 s | Active ticks / 6 cycles | RSS KiB |
|---|---:|---:|---:|
| classic | 0 | 190 | 299316 |
| quiet | 0 | 416 | 360660 |
| studio | 2 | 821 | 352964 |
| studio, reduced motion | 2 | 187 | 361840 |

These are software-rendered process ticks from one run, not frame times, and
say nothing about a GPU or a high-refresh display. Idle cost is at the floor in
every experience. Studio's animated open/close costs about four times classic
in this renderer. The first slice measured 196, 420, 815 and 191 active ticks,
so the added surfaces did not change the controls transition cost. Resident
memory in Quiet and Studio rose by roughly 30 MiB with the added surfaces. No budget is set from a single run.

## Original framebuffer captures

Nineteen 1280x800 PNGs, copied byte-for-byte from the passing job and reviewed
visually. Stills only; transition smoothness was not observed.

| Capture | SHA-256 |
|---|---|
| [Classic controls](screenshots/2026-11-16/experience/01-classic-controls.png) | `156b7fca15c926d608d41625b7cb4fc17a0e3012e2eeaaf3638a963ed1e7b9ee` |
| [Classic desktop](screenshots/2026-11-16/experience/01-classic-desktop.png) | `e4f4fc83128e1a4ce2ad91eb8f0780660512100885ce4a855f002533f4e70198` |
| [Quiet controls](screenshots/2026-11-16/experience/02-quiet-controls.png) | `01134ad58bba2cd0f89b4bf18db450c876246ba8d16e1e044499df02efa38e23` |
| [Quiet desktop](screenshots/2026-11-16/experience/02-quiet-desktop.png) | `5f738ea5d69cc0eba9d7a4adbad79a18574f04deb07ecd602b8349041e321001` |
| [Studio controls](screenshots/2026-11-16/experience/03-studio-controls.png) | `e7584dc9405046070ebbe5631fa26e47e15e83a632b2acaeaaf4665ddbcee91e` |
| [Studio desktop](screenshots/2026-11-16/experience/03-studio-desktop.png) | `5bfc0f3c54021787292cdd1643d34f79575c8fc17733937e134eca8adf213c08` |
| [Studio controls, reduced motion](screenshots/2026-11-16/experience/04-studio-reduced-motion-controls.png) | `f2fdffd42d1777fea6f99585ce12828032203284f527e0d92abbe02b6e1ccce2` |
| [Studio launcher](screenshots/2026-11-16/experience/05-studio-launcher.png) | `440464ea4780459fa1787439cb6b068f1f1ae1dbc3191478b46e8150ca804f51` |
| [Studio launcher, filtered](screenshots/2026-11-16/experience/05b-studio-launcher-search.png) | `c789ed5e646291b0cdb513bae5f8d8767fb4a0a7791c202d59732a16fc88e121` |
| [Studio dock with Foot](screenshots/2026-11-16/experience/06-studio-dock-window.png) | `d1ddbad5108ab7a94f56d790c0345175b4b8c6297f0db00ee00e19b3e6023ddf` |
| [Quiet with Foot and controls](screenshots/2026-11-16/experience/07-quiet-window.png) | `259c30dbd06e53377071718fb90a4479669ed4d771e51e2d58898e1447e24ad3` |
| [Studio toast](screenshots/2026-11-16/experience/08-studio-toast.png) | `2614fe93f49b3a9cd907c22a7106ef6e017b06df9ae745eb7e6f2e4d1bf5860d` |
| [Studio event timeline](screenshots/2026-11-16/experience/09-studio-timeline.png) | `a3079b5bd765f376591d518cb7ef947c00777df3c9bc51bb6659e5950a18e077` |
| [Quiet launcher](screenshots/2026-11-16/experience/10-quiet-launcher.png) | `780093c6f28ff4c94c51fc31ca01189bc4ede815f0ecb3d953f60c17039d3854` |
| [Quiet notifications](screenshots/2026-11-16/experience/11-quiet-notifications.png) | `65056b65b18c39572ba5592d73866f60a06fe37738c3bcf315819c3fce9fdf36` |
| [Studio media, no player](screenshots/2026-11-16/experience/12-studio-no-player.png) | `87a9e6513e1ae37537e42a48b3e24da02a5bcee39d110f15ca23f211a815eefb` |
| [Studio media playing](screenshots/2026-11-16/experience/13-studio-media.png) | `dce7aa8d2a69f55f4276fa7473d0332ebbf9d278433a75566540c5075128ca3d` |
| [Studio media after seek](screenshots/2026-11-16/experience/14-studio-media-seeked.png) | `a77b3e32c86bdd2a6ce1ea764fb57fbc3c4d3f3ade63830365a77377f3bfc2ca` |
| [Quiet media](screenshots/2026-11-16/experience/15-quiet-media.png) | `3a5af645430370d6910fa37da12adc7193c5688057fd2966364f0af618466fb5` |

## Not implemented or not verified

- Performance Center, Today widget and the new lock screens from the mock.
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
