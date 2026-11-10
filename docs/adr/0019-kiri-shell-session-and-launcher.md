# ADR 0019: Session-bound Kiri Shell and desktop-entry launching

Proposed: 2026-11-09. Accepted: 2026-11-10. Status: accepted for the instrumented native x86 VM; [acceptance](../../tests/reports/2026-11-09-m2-03-acceptance.md).

## Context

M2-03 adds the first Kiri Shell panel and launcher to the accepted opt-in
desktop. It must work offline, preserve UWSM session ownership, and leave
terminal recovery usable if the shell stops. Preferences remain M2-04 work.

## Decision

Package the QML and original geometric SVG together as `kirios-shell`, using
the locked Quickshell 0.3.0. Supply the named `kirios` configuration through
Home Manager's upstream Quickshell module. The original background is CC0;
DejaVu Sans is already supplied by the desktop module with its upstream license.
These are replaceable development visuals, not an approved logo or palette.

Disable the generic upstream Quickshell service and supply one namespaced
`kirios-shell.service`. The pinned Home Manager service has `After`/`WantedBy`
but lacks stop propagation. Our service adds `PartOf` and `Requisite` for
`graphical-session.target`, a bounded failure restart policy, and duplicate
instance refusal. There is no additional Hyprland autostart. Reject enabling
the generic service simultaneously. A user can disable the shell independently
through `home-manager.users.<account>.kirios.desktop.shell.enable`.

Render a background and top bar per screen, and one keyboard launcher. List
installed, visible desktop entries using Quickshell's index. Search strings
are data; launch the selected desktop ID using an argument vector to
`uwsm app -- <id>.desktop`. The locked Quickshell strips the `.desktop` suffix
from its IDs; UWSM receives the restored ID and owns application units. This
preserves desktop-entry field handling and keeps apps alive across a shell
restart. User-owned desktop entries carry the normal same-user application
execution trust; the launcher adds no privilege boundary or arbitrary root API.

The panel's lock action requests the existing logind/Hypridle path. The launcher
is not a lock screen. Super+Space toggles it, Enter launches, Up/Down select,
and Escape dismisses it. Existing app, lock and TTY recovery bindings remain.
No mutable preference file is created or managed by this slice.

## Startup follow-ups

Keep direct Hyprland under UWSM. The locked `start/src/main.cpp` lines 104–118
explicitly restart failed compositor instances in safe mode; that conflicts
with ADR 0018's return-to-password-greeter policy. Use the locked
`misc:disable_watchdog_warning` option to suppress only the missing-watchdog
overlay, leaving its `src/main.cpp` log warning and other diagnostics intact.
Actual compositor SIGKILL/greeter recovery must still pass.

Keep Firefox vendor onboarding suppressed and provide `about:blank` as the
default, user-changeable startup homepage using the upstream Preferences
policy with `Status = "default"`. Review real offline first-use captures;
do not interpret a configured default as proof that all vendor tabs disappear.

The pinned UWSM `stop_wm()` requests the compositor stop in systemd job mode
`fail`. A portal still activating can reject that transaction with
`org.freedesktop.systemd1.TransactionIsDestructive`. Super+Shift+E invokes a
private, unprivileged store helper that retries only this specific conflict,
at most five attempts one second apart. Other failures preserve their status
and diagnostics immediately. UWSM still owns shutdown; no forced systemd stop
or second public management command is introduced. A VM fixture deliberately
delays portal activation to exercise logout during this conflict.

## Acceptance and boundaries

Require a real UEFI/Limine native x86 VM: rendered surfaces, keyboard search,
no-result input, real application launches offline, independent application
units, explicit stop/start, crash restart, logout cleanup and fresh password
login. Re-run desktop/password recovery checks, both-architecture evaluation,
formatting and unchanged fixed-installer closure checks. Record evidence and
review actual framebuffer captures before accepting M2-03.

The fixed M1 installer remains console-only. Fresh ISO desktop integration,
ARM graphics, physical GPUs, saved preferences and Secure Boot are separate gates.

## Pinned sources

- [Home Manager Quickshell module](https://github.com/nix-community/home-manager/blob/24f2190587513b9c2f73db112a17844ae912d965/modules/programs/quickshell.nix)
- [Quickshell 0.3.0 desktop-entry API](https://quickshell.org/docs/v0.3.0/types/Quickshell/DesktopEntry/)
- [Quickshell 0.3.0 IPC](https://quickshell.org/docs/v0.3.0/types/Quickshell.Io/IpcHandler/)
- [Hyprland 0.55.4 watchdog startup](https://github.com/hyprwm/Hyprland/blob/v0.55.4/start/src/main.cpp)
- [Mozilla Preferences policy](https://firefox-admin-docs.mozilla.org/reference/policies/preferences/)
- [UWSM 0.26.4 stop transaction](https://github.com/Vladimir-csp/uwsm/blob/v0.26.4/uwsm/main.py)
