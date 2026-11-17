# Resume prompt: Quiet and Studio desktop design

Saved: 2026-11-15. Paste the prompt below into a later KiriOS session, or ask the
agent to read this file and resume from it. Check current repository state before
assuming the recorded status still applies.

---

Continue KiriOS desktop experience design from the existing interactive mock.
Read `AGENTS.md`, `docs/19-brand-and-naming.md`,
`docs/design/desktop-directions.md`, `docs/implementation/desktop-design.md`, and
everything in `docs/design/prototypes/quiet-studio/` first. Use the existing
checkout at `/Users/siyuangao/Documents/Projects/kirios`; inspect local changes
and preserve ongoing work.

## My design requirements

I want two switchable experiences in the same desktop: **Quiet** and **Studio**.
These are both product modes, not competing concepts from which to select one.
"Creative mode" means Studio, not a third experience.

- **Studio:** Miku themed, using her teal color scheme with graphite and magenta
  accents. Incorporate recognizable tie and hair-clip motifs into desktop
  widgets and decorative details. Settings and notifications should feel like
  the VOCALOID editor: tracks, mixer/control lanes, source identities, timeline
  structure and purposeful editor-like controls. Include a dock and music player
  widget. Make this experience fancy and expressive, especially its transitions.
- **Quiet:** simpler, sharp, minimal and grid based. Use precise alignment and
  restrained motion. The current mock's light sage/green palette is a proposal,
  not an explicit requirement or an approved final choice.
- Animate transitions in both experiences, with noticeably richer choreography
  in Studio. Include an immediate reduced-motion alternative and avoid wasteful
  decorative motion while idle, hidden or locked.
- Keep workspace, playback and settings state when switching experiences. The
  difference should include composition, density and interaction treatment,
  beyond changing accent colors.
- Show me **interactive mocks before implementing the real desktop**. I
  explicitly rejected an image-only mock. Let me switch modes, open settings and
  notifications, adjust demo controls and try the dock and music player.

## Existing work to reuse

`docs/design/prototypes/quiet-studio/preview.html` contains the editable inline
interactive mock. It currently includes:

- Quiet/Studio switching, a workspace selector and mode-specific layout/styling.
- Settings with Mixer, Appearance and Session views; volume/brightness sliders,
  focus mode and reduced motion.
- Notification history with dismissal, clear/empty states and a preview alert.
- A dock, searchable demo launcher and simulated Files/Terminal windows.
- Simulated media transport, seeking, track changes, shuffle/repeat and an
  expandable queue. There is no audio output or actual audio analysis.
- Keyboard controls, Escape dismissal, responsive layout and guarded host state
  persistence.

The conversation's copy was saved at
`/Users/siyuangao/.codex/visualizations/2026/11/07/01a1b3ad-8e69-7e73-9638-6cd4c66453a4/kirios-quiet-studio.html`.
Use the repository copy as the durable source. For a later inline preview,
follow the available visualization instructions and write to that session's
authorized durable visualization directory; the old session path may not be
writable or available.

All data and controls are simulated and must remain clearly identified. The mock
does not control the host, execute commands, read user files or contact backend
services. Its geometric Miku motifs do not include official character artwork
or music. The production Quickshell shell and NixOS configuration were not
changed by this design work.

On November 15, 2026, static syntax/DOM checks and 41 browser checks passed. The
record in `validation.json` covers the actual revision and limitations. Browser
tests covered both modes at viewport widths 1024, 736, 520, 375 and 320 px.
Trusted keyboard/pointer focus return still needs verification: the automated
preview blocked programmatic focus without user activation. Browser mock checks
are not Quickshell, NixOS, real audio or GPU performance acceptance.

## What to do next

1. Restore and present the interactive mock so I can continue reviewing it. Use
   any new feedback I provide to refine the existing design. Keep the exact
   visuals provisional; selecting both experiences did not approve the current
   pixels, palette, layout or timing for production.
2. Document decisions, feedback, unresolved questions and changes beside the
   prototype. Keep `desktop-directions.md` and the desktop design plan aligned.
3. Before real implementation, finish semantic tokens, component/backend states,
   keyboard behavior and the versioned preferences migration. Extend coverage
   to unavailable/error states, Welcome and lock/greeter. Preserve the strict
   v1 runtime-preferences contract until a migration is designed.
4. Once I move us from mock review into implementation, start with one measured
   Quickshell settings open/close slice. Use Quickshell/QML for shell surfaces
   and local animation, and Hyprland for compositor/window/workspace behavior.
   Verify APIs and configuration against the repository's pinned versions.
5. Measure against the existing shell on the same Linux runner before expanding
   widgets. Test reduced motion, interrupted transitions, restart, locking,
   logout and recovery. Then integrate real notifications, media and dock
   behavior in small working slices. Do not present decorative random spectrum
   bars as real audio telemetry.

Follow `docs/implementation/development-workflow.md` for implementation: the Mac
owns source and Git; Linux performs native builds and VM tests through the
existing snapshot/job workflow. Remote clones and jobs stay under the user's
Documents directory. Use ignored private runner configuration rather than
putting host addresses or credentials into committed prompts. Keep both
architectures in evaluation and retain narrow privilege boundaries.

Keep the mock source, design notes, test evidence and plan organized in the
repository. Report what changed, what was actually tested and what remains
unverified. Resume with interactive design review; do not skip straight to a
production shell rewrite.
