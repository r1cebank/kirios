# Quiet and Studio interactive concept

Date: 2026-11-15. Status: interactive design draft for user review; not a
Quickshell implementation or a guest screenshot.

The user requested two experiences, with animated transitions in both. Quiet is
sharp, minimal and grid based. Studio is expressive and Miku themed, with
VOCALOID-editor-inspired settings and notifications, a dock and a music widget.
The follow-up explicitly requested an interactive mock rather than images.
Both modes belong in the product; there is no third creative mode.

## Files and review

- `preview.html`: self-contained interactive fragment used in the conversation.
- `validation.json`: browser checks for this revision, with scope and limitations.
- [RESUME-PROMPT.md](RESUME-PROMPT.md): reusable instructions and handoff context
  for continuing this design in a later session.

Switch Quiet/Studio at the top; open Controls and try Mixer, Appearance and
Session; open notifications, dismiss/clear events and preview an alert. Try the
dock, application search and media playback/queue. Escape closes panels; focus return to the opener is implemented but needs
trusted keyboard/pointer verification (the automated preview blocked focus
without user activation). Mode switching preserves shared workspace,
volume, brightness, focus and media state. Reduced motion removes transitions
and spectrum motion; the OS preference supplies its initial value.

All media, events, workspaces, app windows and controls are simulated. Playback
advances a demo timeline without sound. Brightness changes only preview art.
The mock cannot run commands, read files, change system settings or send network
requests. Sample song titles are fictional; no music or official artwork is
included. The geometric Miku motifs are concept decoration, not a new KiriOS
logo. Character artwork and other assets require a separate sourcing decision.

## Proposed visual and motion contract

| Element | Quiet | Studio |
|---|---|---|
| Palette | Sage/off-white, dark green text and accent | Graphite, Miku teal, magenta hair-clip accents |
| Geometry | Square edges, grid alignment, restrained surfaces | Tie and ribbon shapes, hair-clip dock caps, rounded outer surfaces |
| Settings | Two-column grid, one column at narrow widths | Mixer-style horizontal lanes with source identities and a beat ruler |
| Notifications | Plain source/message rows | Timeline-like message blocks aligned to source tracks |
| Media | Compact title/transport with optional queue | Artwork motif, transport and simulated spectrum; optional queue |
| Opening motion | 150 ms short translation | 360 ms reveal; lanes stagger by 40/70/100 ms |
| Dock hover | Small 3 px lift | 9 px lift and 1.1 scale |
| Reduced motion | Immediate transitions | Immediate transitions and still artwork |

The concept changes layout as well as colors. Both modes expose the same
actions. Fancy Studio motion is concentrated in interactions; artwork stays
still when playback is paused. Narrow layouts reflow instead of shrinking the
desktop. The preview intentionally uses browser fonts; packaged typography,
scaling, touch input and accessibility require separate qualification.

## Implementation plan after review

1. Record user feedback on both modes, including Quiet's proposed light palette,
   Studio motif strength, density and motion. Extend designs to backend states,
   Welcome and lock/greeter. No visual details are accepted by this draft alone.
2. Extend semantic tokens in the existing desktop theme source. Define mode and
   reduced-motion ownership, a versioned runtime-preferences migration and
   defaults before adding fields to the strict v1 preferences document.
3. Build one settings open/close interaction in the pinned Quickshell session.
   Use QML for shell surfaces and local motion. Reserve Hyprland for compositor
   window/workspace behavior; verify APIs and configuration against the pinned
   versions before enabling compositor animations.
4. Measure idle/active CPU, frame timing and memory against the current shell on
   the same Linux VM. Set explicit budgets from that baseline. Test keyboard
   entry/return, interrupted transitions, reduced motion, restart, logout,
   locking and compositor recovery. Keep the existing static fallback.
5. Connect notification and media slices one at a time. Quickshell notification
   and MPRIS integrations are planned backend candidates, not bindings exercised
   by this mock. Specify no-player, unsupported-action, empty, unavailable,
   offline, permission and error states before acceptance. A genuine spectrum
   needs a measured audio-data source; do not ship random bars as telemetry.
6. Add the dock and mode-switch choreography with shared state. Qualify the
   complete slice on x86_64 and ARM64; physical GPUs, multiple monitors and high
   refresh rates remain later hardware qualification.

Shell components must retain the existing user/session privilege boundary and
typed backend requests. A settings lane or dock button must never gain arbitrary
shell execution or root access. Declarative tokens and mutable preferences keep
separate owners. No production modules, dependencies or preferences were changed
for this concept.

## Validation scope

The bundled visualization renderer checks JavaScript syntax and static DOM
references. An isolated Chromium 158.0.8127.18 headless browser exercised mode switching,
volume/state retention, reduced motion, notification empty/preview states,
Escape dismissal, playback, track changes and launcher empty results. Layout
checks cover both modes and settings/notifications/launcher at viewport widths
1024, 736, 520, 375 and 320 px. See `validation.json` for the observed results.

The renderer's preview adds outer padding, so effective content widths are
smaller than those browser viewport widths. Screens were inspected locally;
these are browser concept checks, not Quickshell, NixOS, real audio, accessibility
certification or GPU performance acceptance. VM/ISO tests were not run because
the change contains only design documents and mock source.

For a fresh syntax check, use the installed visualization renderer:

```sh
python3 /path/to/visualize/scripts/render.py \
  docs/design/prototypes/quiet-studio/preview.html --check
```

To inspect using that renderer, replace `--check` with `--serve --port 8767`.
The source is an inline fragment and expects the host's Lucide icon runtime;
opening the fragment alone does not reproduce the full hosted preview.
