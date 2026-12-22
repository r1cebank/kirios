# Kiri Desktop: Quiet and Studio

Updated: 2026-11-15. The user selected two switchable experiences: Quiet and
Studio. They are modes of one desktop, not alternatives from which to choose
one. Exact styling and motion remain under review in the
[interactive prototype](prototypes/quiet-studio/README.md). VM screenshots remain
evidence of the working development shell, not this concept. Follow the
[design sequence](../implementation/desktop-design.md) and
[brand contract](../19-brand-and-naming.md).

A [second interactive pass](prototypes/quiet-studio-v2/README.md) (2026-11-16)
redraws both experiences from scratch for comparison.

**Built, 2026-11-16 to 2026-11-19.** The user chose the second pass, and both
experiences now run in Kiri Shell beside classic. The bar,
dock, controls, mode transition, launchers, notifications, MPRIS media, Today
widget with the [task store](../implementation/tasks.md), the
[shell-drawn lock](../adr/0024-shell-drawn-session-lock.md), terminal palettes
and pointer themes are built. The
[experience report](../../tests/reports/2026-11-16-desktop-experience.md)
records the VM evidence and what remains unverified. The Performance Center
waits on the M5 backend. Today has no calendar source. The experience choice
is saved ([ADR 0027](../adr/0027-saved-experience.md)). The table below records the earlier first-pass candidates;
where it differs from the second pass, the built shell follows the second pass.

## Two coherent experiences

| Element | Quiet | Studio |
|---|---|---|
| Character | Calm desktop with a compact, predictable panel | More expressive desktop with larger contextual surfaces |
| Desktop | Sharp, minimal grid; generous empty space | Miku-inspired tie, twin-tail ribbon and magenta hair-clip geometry |
| Navigation | One 56-unit top panel; applications left, clock center, status and controls right | Compact top status strip and an application dock; avoid duplicating app launch controls across both |
| Palette draft | Sage `#e8ebe5`, surface `#f4f5f0`, text `#24372f`, green `#24654f` | Graphite `#10191c`, surface `#19252a`, text `#e6f5f2`, Miku teal `#39c5bb`, magenta `#ed75a7` |
| Typography | Existing packaged DejaVu Sans, restrained weights and 12/14/18/24 scale | Same packaged family and scale, with stronger section headings |
| Shape | Square edges, precise alignment, thin dividers | Rounded outer surfaces, sharp editor lanes, tie and hair-clip accents |
| Launcher | Centered search surface; keyboard focus starts in search; clear empty results | Centered search with grouped results; keep keyboard-first navigation and a compact fallback |
| Quick settings | Compact two-column control grid | VOCALOID-editor-inspired mixer lanes, control identities and beat ruler |
| Notifications | Plain source/message rows | Source tracks and timeline-like message blocks; editor-inspired controls |
| Media | Compact title/playback state expands on demand | Artwork/details surface expands from the compact control; no animation when idle or unavailable |
| Welcome/settings | Simple guided pages using the same focus, button and spacing language | Larger cards and progress context; Skip and Close remain equally discoverable |
| Lock/greeter | Reuse palette and typography while keeping authentication visually distinct | Reuse surfaces and type; decorative assets must not obscure authentication errors |

Palette values and sizes above are candidates. Contrast, scaling, licensing of
any later assets and physical display behavior require qualification. These
drafts do not add fonts, wallpapers, dependencies or runtime preferences.

## Shared interaction and motion specification

- Keep a visible keyboard focus ring, labeled controls and a proposed 44-unit minimum interactive target. Escape dismisses transient surfaces without silently saving state. Preserve the tested launcher and TTY recovery paths.
- Make loading, offline, unavailable, permission-denied, empty and error states part of each component design. Display real backend observations; visibly label mock telemetry in concept artifacts.
- Prototype panel-to-quick-settings opening first. Quiet proposes a short translation at 120–180 ms; Studio proposes a reveal with staggered lanes at 280–420 ms. The interactive concept uses 150/360 ms. These are design candidates, not qualified compositor timings.
- Reduced motion uses immediate state changes. Hidden, locked and idle views have no continuous decorative animation. Avoid expensive blur, particles and continuously changing backgrounds in the initial prototype.
- Record focus entry/return, outside-click behavior, keyboard traversal and interruption during transitions. Closing, relocking and restarting must not leave a stuck input layer.
- Use semantic tokens for surfaces, text, focus, accent, warnings, spacing and motion. Keep the existing immutable token source and user-owned preference boundary. A reduced-motion preference or new layout data needs an explicit schema/migration decision before implementation.

## Review and next artifact

Review both modes through the interactive desktop, settings, notifications,
dock and media concept. Preserve workspace and control state when switching.
The requested experience split is settled; palette, layout, motifs and animation
details still need user feedback. Welcome, lock/greeter and backend failure states
need further design coverage.

The M2 fresh-ISO gate has passed. After concept review, implement one real
Quickshell interaction, measure it against the existing shell, and capture its
reduced-motion and recovery behavior before expanding widgets. The richer
Performance Center remains tied to the M5 backend.
