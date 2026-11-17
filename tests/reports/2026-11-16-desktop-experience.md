# Quiet and Studio session experiences: first shell slice

Date: 2026-11-16. Status: instrumented x86_64 UEFI VM test passed. This is a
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
- Hyprland gaps, borders, rounding and animation follow the experience through
  a fixed `hyprctl --batch` argument built in the shell; classic runs
  `hyprctl reload`. Reduced motion disables shell and compositor animation.
- Experience and reduced motion are session state. The strict v1 preferences
  document is unchanged and no migration exists.

Pinned versions observed in the locked Nixpkgs: Quickshell 0.3.0, Hyprland 0.55.4.

## Evidence

Job `6f400d89e28b4f83bf0cde51f2365689` passed, exit 0:
`2026-11-16T14:16:16+00:00` through `2026-11-16T14:23:26+00:00`. VM script
244.41 seconds. Snapshot
`57b92acf0deee50d4ed212f29f69aff6e45dabd5d185c71304f0fc477cc2b00d`, base Git
revision `46337ec` with uncommitted changes.

```sh
nix --extra-experimental-features 'nix-command flakes' build \
  --no-write-lock-file --no-link --print-out-paths -L --max-jobs 1 --cores 4 \
  path:.#checks.x86_64-linux.desktop-experience-vm
```

Four earlier runs of the same check failed and were fixed: a test coordinate
(the Quiet rail reserves 40 units, so the bar begins at x=40), a rail margin
that left an empty corner, a nondeterministic expectation in the rapid
open/close step, and a real defect where reduced motion did not disable
compositor animation because a dependent binding had not yet updated.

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
11. No QML load, reference or type errors in the shell journal.

## Regression

Job `b7b80713b641414eb7928c4a313a5920` passed, exit 0, on the same snapshot:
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
| classic | 0 | 196 | 302456 |
| quiet | 2 | 420 | 322244 |
| studio | 0 | 815 | 326932 |
| studio, reduced motion | 0 | 191 | 337516 |

These are software-rendered process ticks from one run, not frame times, and
say nothing about a GPU or a high-refresh display. Idle cost is at the floor in
every experience. Studio's animated open/close costs about four times classic
in this renderer. No budget is set from a single run.

## Original framebuffer captures

Nine 1280x800 PNGs, copied byte-for-byte from the passing job and reviewed
visually. Stills only; transition smoothness was not observed.

| Capture | SHA-256 |
|---|---|
| [Classic desktop](screenshots/2026-11-16/experience/01-classic-desktop.png) | `41170f20c533a3f387bb93e73f0633ba99eaa442c5c79bae15d1f8dc2b6b5e35` |
| [Quiet desktop](screenshots/2026-11-16/experience/02-quiet-desktop.png) | `8a1cb4c8f0161fe23f0ca97d9ceb30ce45ec25785a199e877b745457c09f0809` |
| [Quiet controls](screenshots/2026-11-16/experience/02-quiet-controls.png) | `02c2a4cdd091af3852e67eef3fe8003ac24ce339a1eb7e6f090116da87dffba8` |
| [Studio desktop](screenshots/2026-11-16/experience/03-studio-desktop.png) | `e379acc00b19550e53104a69415c0afd663103c950ecc6e7595cb10fd8fdd5b9` |
| [Studio controls](screenshots/2026-11-16/experience/03-studio-controls.png) | `d4309aff3dfd6b7ea905e3f5e4809e3d498e8a6d8c5983c31989f3cad5b3f37b` |
| [Studio controls, reduced motion](screenshots/2026-11-16/experience/04-studio-reduced-motion-controls.png) | `19dcaa5a0459cf97e242f3f15643b25f56f1fa54f58ad28c80baa6c8fbe47dc2` |
| [Studio launcher](screenshots/2026-11-16/experience/05-studio-launcher.png) | `bebacb54d95fc57aa000ed2fd6e1292ad59fe6a4dee46e9fbf469428515c2cb2` |
| [Studio dock with Foot](screenshots/2026-11-16/experience/06-studio-dock-window.png) | `807c9ce195f5d4b1f524d2f23881c9dfc3f8c38c37beea6c3d39a321286dec6b` |
| [Quiet with Foot and controls](screenshots/2026-11-16/experience/07-quiet-window.png) | `76f1ca65786294864f129f9ab97bf9afba50ba47b18f7088eb0ebbdaa7e6452e` |

## Not implemented or not verified

- Themed launchers, notifications, media, Performance Center, Today widget and
  the new lock screens from the mock. The launcher is the existing list with
  the experience palette.
- No volume, brightness, Wi-Fi or Bluetooth controls: no backend exists.
- Persistence of the experience and reduced-motion choice.
- Tab traversal inside the Quiet and Studio controls; they are pointer and Escape only.
- Foot, Hyprlock and GTK applications keep the declarative classic palette.
- The Studio wallpaper's gradient renders differently in Qt's SVG renderer than in the browser mock.
- The dock pins a fixed list of three desktop IDs.
- Animation quality, physical GPU, multiple monitors, scaling and ARM.
- Mock fonts are not packaged; the shell uses DejaVu.
