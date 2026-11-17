# Kiri Desktop visual and motion design plan

Updated: 2026-11-15. Status: Quiet and Studio selected as two experiences;
interactive concept available for review. Production styling remains unchanged.

Begin visual design after [M2-04 acceptance](../../tests/reports/2026-11-10-m2-04-acceptance.md), alongside M2-05 Welcome/diagnostics. Begin complex widget implementation after the fresh-ISO desktop gate. This keeps design moving while preserving the [ordered backlog](backlog.md).

The current Kiri Shell is a working foundation and development style. Its screenshots demonstrate behavior, not an approved final palette, typography, logo or animation language. Follow [the naming contract](../19-brand-and-naming.md).

[Experience directions](../design/desktop-directions.md) describe Quiet and
Studio across the desktop, shell surfaces and motion. The
[interactive concept](../design/prototypes/quiet-studio/README.md) lets the user
switch modes and try settings, notifications, the dock and simulated media.
This is design evidence; measured Quickshell prototypes remain pending.

A [first shell slice](../../tests/reports/2026-11-16-desktop-experience.md)
(2026-11-16) implements Quiet and Studio as session experiences with their bar,
dock, controls, mode transition and compositor look, and passes an instrumented
VM test. Classic remains the default; nothing is persisted or approved.

## Sequence and deliverables

| Stage | When | Deliverable and completion evidence |
|---|---|---|
| Visual direction | Interactive review now; M2 fresh-ISO gate passed | Two selectable experiences: Quiet uses a sharp minimal grid; Studio uses Miku colors/motifs and VOCALOID-editor-inspired settings/notifications. Review the interactive concept, then extend coverage to Welcome and errors. Record feedback before changing product defaults. |
| Design system | After interactive concept review | Semantic color, type, spacing, radius, elevation and motion specifications for both modes; component/state inventory; keyboard and reduced-motion behavior. Extend the existing token source instead of creating a parallel theme store. |
| One animated prototype | After the M2 fresh-ISO gate | Implement one panel-to-quick-settings interaction in the real Quickshell session. Capture video and measure idle versus active CPU, frame times and memory. Keep a static fallback. |
| Useful widget slices | After prototype acceptance | Add notifications, media, network/Bluetooth and calendar one at a time, with explicit empty, unavailable, offline and error states. Each widget needs a functioning backend and VM evidence before the next is expanded. |
| Performance Center | M5 | Bind the richer animated performance widget to M5 capability, telemetry and authorized control contracts. Clearly label mock data in earlier design artifacts. |
| Hardware polish | M7 | Qualify display scaling, multiple monitors, physical GPU behavior, keyboard accessibility and measured animation cost on supported hosts. |

## Initial design coverage

Design the desktop as a coherent set: wallpaper and panel; launcher and search;
quick settings; notification center and toasts; media controls; Welcome and
appearance settings; lock screen and greeter. Specify hover, focus, pressed,
disabled, loading and error states rather than only a static ideal screen.

Start with a compact default and an expanded flyout for the prototype. Free
placement, an extensive dashboard and arbitrary downloadable widget code need
separate layout, migration and security designs; they are not part of this slice.

## Motion and runtime requirements

- Motion communicates opening, closing, selection and state changes. Avoid continuous decorative animation in idle, hidden or locked views.
- Define duration/easing tokens and immediate reduced-motion equivalents. The current `motionMs: 0` baseline stays valid until an animated implementation is qualified.
- Support keyboard focus and dismissal, readable contrast and scalable text. Record measured results; do not claim accessibility certification from palette tests alone.
- Reuse the session-bound shell service and user-owned preference boundary. New preference fields require an explicit schema/migration decision; do not silently expand the strict v1 document.
- Widgets consume typed data and narrow requests. UI components do not gain arbitrary shell execution or root access.
- Test shell restart, logout/login, locking and compositor failure with the prototype enabled. A visual feature must retain the existing recovery paths.

## Evidence and acceptance

Keep design specifications and licensed assets under `desktop/` as they become
implementation inputs. Store measured results, original screenshots and motion
captures with a dated report under `tests/reports/`; link it from the backlog.
Distinguish static concepts, interactive mockups and actual guest captures.

Before accepting the prototype, set explicit animation and idle-resource budgets
from measurements of the existing shell on the same runner. Record renderer,
resolution, refresh rate and workload. The current x86 virtio/llvmpipe VM can
qualify behavior and fallback paths; hardware and high-refresh performance remain
separate qualification. No performance numbers or visual direction are approved
by this plan alone.
