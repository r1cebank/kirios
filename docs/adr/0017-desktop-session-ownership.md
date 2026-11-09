# ADR 0017: One desktop session manager and staged VM qualification

Date: 2026-11-09. Status: accepted for the instrumented native x86 VM.

## Context

The fixed native x86 and ARM console installers have passed M1. M2 needs an
actual rendered session without weakening that installation boundary or
mistaking an instrumented NixOS test VM for fresh-ISO desktop acceptance.
Hyprland, UWSM, Home Manager and idle tools can otherwise start overlapping
session targets or duplicate user services.

## Decision

Expose opt-in `kirios.desktop.enable` through a reusable NixOS module. Use the
locked NixOS Hyprland module with UWSM and Xwayland, upstream portal/audio
options and integrated Home Manager for the core account. UWSM alone owns the
graphical session. Reject Home Manager's additional Hyprland systemd session
integration. One Home Manager Hypridle service follows `graphical-session.target`.
The system supplies a PAM service for Hyprlock; no UI receives a root shell or a
new privilege API.

Add x86 and ARM evaluation templates and a native x86 UEFI/Limine desktop test.
Do not enable the desktop on the accepted M1 installer targets yet. The later
M2 gate must integrate the desktop and shell into the fresh installation path
and repeat actual ISO installation and offline login. Physical and ARM graphics
remain separate qualification work.

Keep immutable session/lock/idle configuration in Home Manager and reserve
mutable Kiri Shell preferences for M2-04. Select Hyprlang explicitly for the
locked Hyprland 0.55.4 parser; revalidate this choice at a compositor update
rather than relying on Home Manager's release-dependent default. The initial
palette is replaceable styling, not an approved brand identity.

## Consequences and evidence

TTY login remains available; the product has no desktop autologin or forced
compositor restart loop. Disabling the desktop module returns to the console
profile. The test driver's root channel is instrumentation, and its VM passwords
are generated at runtime without logging keyboard input. A software-rendered
virtual GPU does not qualify accelerated physical hardware or gaming. Virtual
audio sink discovery does not establish audible physical output. Secure Boot
remains unsupported.

See the [desktop runbook](../implementation/desktop.md) for ownership, bindings,
exact reproduction commands and the outstanding fresh-install MVP gate.
The [M2-01 acceptance report](../../tests/reports/2026-11-09-m2-01-acceptance.md)
records real virtio/llvmpipe rendering, application/portal/audio checks, actual
idle locking, PAM unlock and TTY recovery; both architectures evaluate and the
four accepted M1 installed-system closures remain identical.
