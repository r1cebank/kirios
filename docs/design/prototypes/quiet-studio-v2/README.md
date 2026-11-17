# Quiet and Studio interactive mock, second pass

Date: 2026-11-16. Status: design draft for user review. This is a browser mock,
not a Quickshell implementation or a guest capture. It was drawn from scratch
from the requirements in [the resume prompt](../quiet-studio/RESUME-PROMPT.md)
and does not reuse the pixels of the [first concept](../quiet-studio/README.md).
Nothing here is approved for production.

`mock.html` is one self-contained page fragment (it has no doctype because it is
also published as a hosted artifact, which supplies the document skeleton). It
loads three Google Fonts families and otherwise makes no network requests.

## What to try

- Switch Quiet/Studio above the screen, with `M`, or in Controls > Appearance.
- Workspaces `1`-`4`. Workspace 1 starts empty so the desktop widgets show;
  2 and 3 hold tiled windows. Dock icons open or focus apps; windows retile.
- Controls (`C`): Mixer, Appearance, Session. Notifications (`N`): dismiss,
  clear, send a test alert; Focus holds the toast. Launcher (`/`).
- Music player: play, seek, previous/next, shuffle, repeat, queue.
- Performance Center (`G`, or the gauge in the bar): request Eco, Balanced,
  Performance or Auto; the UI changes only after a simulated backend
  confirmation. "Demo host: ARM VM" shows Performance unsupported, GPU telemetry
  unavailable and no battery row.
- Lock from the dock or Session. Reduced motion removes every transition.

Workspace, windows, volume, toggles, notifications and playback are one state
shared by both experiences.

## Design proposals in this pass

| Element | Quiet | Studio |
|---|---|---|
| Ground | Cool mist with a visible 40-unit grid; everything sits on it | Graphite with twin-tail sweeps, hair-clip blocks and an outlined 01 |
| Palette | Mist, ink, one accent (cobalt, pine or rust) | Teal, graphite, magenta; amber and sky only as track identities |
| Navigation | 40-unit top bar and a left rail | Floating strip with workspaces as measures; bottom dock with hair-clip caps |
| Windows | Gap 8, border 2, square | Gap 12, teal-to-magenta border, rounding 14 |
| Controls | Two-column toggle grid, three sliders | Editor lanes: track identity, mute, beat ruler, one-shot playhead |
| Notifications | Plain rows | Source tracks on a 60-minute timeline with a detail card |
| Launcher | Index grid: category column, numbered cells | Arrangement view: categories are tracks, apps are clips, search dims non-matches |
| Performance Center | Mode row, reason line, sparkline table | Tempo pads, automation-curve lanes per sensor |
| Today widget | Agenda table with task checkboxes | Day arrangement with clips, task keyframes, now-line, next-up card |
| Media | Grid card | Cover, piano-roll seek bar, round transport |
| Motion | 140 ms translate; 260 ms mode shutter | 380 ms overshoot, staggered lanes; 740 ms diagonal mode sweep |

The page's table "What each surface maps to" lists the Quickshell and Hyprland
feature each surface would use. Those module and option names are candidates and
have not been checked against the pinned nixos-26.05 inputs.

## Second revision, 2026-11-16

User feedback: liked the direction; asked for launchers themed per experience,
for Studio to draw on the VOCALOID editor, DAWs, MMD, code and models, and
noted the performance mode was missing. Added the two launchers, the
Performance Center following `docs/09-performance-center.md`, the Stage widget,
and simulated Voice Editor, DAW, Stage, Model Shelf and Code windows.

Assumptions to confirm: "performance mode" was read as the Performance Center
and its power modes, not a third desktop experience; "models" was read as 3D
models. App names are roles; OpenUtau, Ardour and Blender are mentioned as
examples only and no packaging or licensing decision is implied.

## Third revision, 2026-11-16

User feedback: the Stage widget's stick-figure rig looked ugly; would the
launcher work with many applications? The rig is replaced by a stage floor with
rings and two light beams over a six-bone keyframe sheet. The launcher now
opens on a 64-entry demo catalogue (55 are placeholders), with a switch back to
the 9 real demo apps. Quiet scrolls its cell grid and shows live per-category
counts. Studio wraps clips four to a row inside each track, adds a Pinned
track, lets tracks fold, and on search hides non-matching clips and empty
tracks. Arrow keys move in two dimensions; Left/Right only while the query is
empty.

## Fourth revision, 2026-11-16

User feedback: the Stage widget still looked poor and did nothing; the lock
screen should carry the Miku theme. The Stage widget is removed from the
desktop (the stage view remains only inside the simulated Stage app). In its
place is a Today widget: Studio shows the day from 08 to 22 as an arrangement
with calendar and focus clips, task keyframes, a now-line and a next-up card;
Quiet shows an agenda table. Events can be selected and tasks checked, and the
state is shared between experiences. It needs a calendar and task source that
the project has not chosen.

The Studio lock screen puts the time inside a headset ring with ear pads and a
mic boom, twin tails with hair clips, a tie, hair-clip colon dots and an
outlined 01, plus a now-playing chip. The Quiet lock uses the grid, a 240-unit
time and one row for unlock and errors. Both show a failed-attempt state that
the artwork does not cover. The Studio lock as drawn exceeds what Hyprlock
draws; it would need Quickshell's session-lock surface with PAM, or a static
image fallback. Replacing the locker is a security decision that needs an ADR.

## Fifth revision, 2026-11-16

User feedback: the Studio dock hover, and the dock generally, needed rebuilding.
The old hover (9 px jump, 1.14 scale, solid teal fill) is replaced: a pad lifts
7 px with a teal outline, its neighbours lift 2 px, and a label shows the app
name and workspace. The dock is now pads on a rail with a round teal launcher
pad, slimmer hair-clip caps, teal dots for running apps and a magenta playhead
that slides to the focused app. Running apps that are not pinned get their own
group. Quiet's rail gained the same labels, to its right. Discussed but not
drawn: MPRIS for the player, in-shell focus, and a self-owned task store
written through `kirictl`.

## Limits and open items

- The Performance Center telemetry is random-walk demo data. Its backend is M5.

- All data is simulated. No audio, no host control, no commands. The piano-roll
  pattern is seeded from the track index and is decoration, not audio analysis.
- Fonts (IBM Plex Sans/Mono, M PLUS Rounded 1c) are proposals that would need
  packaging; the shell ships DejaVu Sans.
- Brightness, Wi-Fi and Bluetooth have no backend yet. Unavailable, offline,
  no-player and error states are not drawn. Welcome and the greeter are not
  covered.
- Persisting the experience and reduced-motion choice needs a versioned
  preferences migration; the strict v1 document is unchanged.
- Checked on 2026-11-16 by loading the file in a Chromium pane: no console
  errors; both modes, both panels, Appearance, workspace switching, app launch
  and tiling were exercised by script and inspected in screenshots. Not checked:
  real pointer and keyboard focus return, the animated transitions (inspected
  with reduced motion on), phone-width layout, contrast measurements.
