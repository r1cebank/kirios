# Kiri Desktop: visual direction drafts

Date: 2026-11-11. Status: written concepts for review, not approved styling or
implemented mockups. The current VM screenshots remain evidence of the working
development shell. Follow the [design sequence](../implementation/desktop-design.md)
and [brand contract](../19-brand-and-naming.md).

## Two coherent directions

| Element | Quiet | Studio |
|---|---|---|
| Character | Calm desktop with a compact, predictable panel | More expressive desktop with larger contextual surfaces |
| Desktop | Restrained geometric wallpaper; generous empty space | Soft geometric composition; optional plain background remains available |
| Navigation | One 56-unit top panel; applications left, clock center, status and controls right | Compact top status strip and an application dock; avoid duplicating app launch controls across both |
| Palette draft | Ink `#181825`, surface `#232334`, text `#cdd6f4`, teal `#94e2d5` | Charcoal `#18191d`, surface `#24262d`, text `#eef0f2`, amber `#f6c177` |
| Typography | Existing packaged DejaVu Sans, restrained weights and 12/14/18/24 scale | Same packaged family and scale, with stronger section headings |
| Shape | 12-unit corners, thin focus borders, 8/12/16/24 spacing scale | 16-unit surface corners, 8-unit inner controls, same spacing scale |
| Launcher | Centered search surface; keyboard focus starts in search; clear empty results | Centered search with grouped results; keep keyboard-first navigation and a compact fallback |
| Quick settings | Panel control opens a right-aligned flyout with clear labeled rows | Panel control expands into a grid of labeled tiles with details below |
| Notifications | Toasts at the upper right, history in the same region | Grouped history in a wider right-side surface; toasts retain a single consistent anchor |
| Media | Compact title/playback state expands on demand | Artwork/details surface expands from the compact control; no animation when idle or unavailable |
| Welcome/settings | Simple guided pages using the same focus, button and spacing language | Larger cards and progress context; Skip and Close remain equally discoverable |
| Lock/greeter | Reuse palette and typography while keeping authentication visually distinct | Reuse surfaces and type; decorative assets must not obscure authentication errors |

Palette values and sizes above are candidates. Contrast, scaling, licensing of
any later assets and physical display behavior require qualification. These
drafts do not add fonts, wallpapers, dependencies or runtime preferences.

## Shared interaction and motion specification

- Keep a visible keyboard focus ring, labeled controls and a proposed 44-unit minimum interactive target. Escape dismisses transient surfaces without silently saving state. Preserve the tested launcher and TTY recovery paths.
- Make loading, offline, unavailable, permission-denied, empty and error states part of each component design. Display real backend observations; visibly label mock telemetry in concept artifacts.
- Prototype panel-to-quick-settings opening first. Quiet proposes a short fade/translation; Studio proposes expansion from the triggering control. Candidate durations are 120–180 ms and 160–220 ms respectively, pending measurement.
- Reduced motion uses immediate state changes. Hidden, locked and idle views have no continuous decorative animation. Avoid expensive blur, particles and continuously changing backgrounds in the initial prototype.
- Record focus entry/return, outside-click behavior, keyboard traversal and interruption during transitions. Closing, relocking and restarting must not leave a stuck input layer.
- Use semantic tokens for surfaces, text, focus, accent, warnings, spacing and motion. Keep the existing immutable token source and user-owned preference boundary. A reduced-motion preference or new layout data needs an explicit schema/migration decision before implementation.

## Selection and next artifact

Compare both directions with static desktop, launcher, quick-settings, Welcome
and error-state mockups. Select a direction before replacing product defaults;
no direction is selected by this document. Then implement one real Quickshell
interaction after the fresh-ISO M2 gate, measure it against the existing shell,
and capture its reduced-motion and recovery behavior before expanding widgets.
The richer Performance Center remains tied to the M5 backend.
