# ADR 0018: Password greeter and offline desktop applications

Date: 2026-11-09. Status: accepted for the instrumented native x86 VM.

## Context

M2-01 qualified the pinned Hyprland/UWSM session on the x86 virtio/llvmpipe
fixture. M2-02 needs a usable login path, basic applications and recovery when
the compositor cannot run. Authentication must not depend on the graphical
session it is supposed to start, and credentials must remain runtime state.

## Decision

Use the pinned NixOS `services.greetd` module with packaged tuigreet on TTY1.
Enable it by default inside the opt-in desktop profile, with
`kirios.desktop.greeter.enable = false` available for manual-session testing.
This is a text greeter that starts a graphical desktop after PAM authentication.
Its greeting names KiriOS and the independent Ctrl+Alt+F2 recovery console.

Expose only the upstream-generated branded Kiri Desktop UWSM entry in the
session menu. The pinned tuigreet selects the sole entry by default when no
free-form command is configured; its status shows the session name instead of
a raw store path. Execute that entry directly, without another UWSM wrapper. Keep the greeter unprivileged under
the upstream `greeter` account. Reject greetd initial autologin and console
autologin, and override upstream greetd PAM's null-password allowance to false.
No authentication material is a Nix value. A new account remains locked until
provisioned at runtime.

Retain Foot and add Firefox and Thunar through their pinned NixOS modules.
Home Manager supplies keyboard bindings, using `uwsm app` for application
lifetime and environment. Browser profiles, browsing state and user documents
remain writable user data; no browser profile or Thunar settings are generated
as read-only Home Manager links. Suppress the browser vendor first-run navigation with the upstream-supported
empty `OverrideFirstRunPage` policy; distribution onboarding belongs to Kiri
Welcome. Ordinary browser profile settings remain writable. First use requires
no Git authentication or external asset download. Browser update ownership follows the pinned NixOS
package and the accepted stable-release maintenance policy.

Do not automatically restart a failed compositor into the same session. End the
session and return to password authentication. TTY2 must remain independently
usable even if greetd is stopped. Recovery uses the existing password-protected
wheel/sudo policy; there is no new privileged UI command or allowlist expansion.

## Qualification and consequences

Keep the M2-01 manual-session/idle test, disabling its greeter explicitly. Add a
separate real UEFI test for negative and positive greeter authentication,
offline application use, logout, compositor SIGKILL, TTY recovery with greetd
stopped, password sudo recovery and disk-backed reboot/login. Generate the
password only inside the running VM and disable keyboard logging for secret
entry. Review actual framebuffer captures before publishing selected evidence.

Both architectures must evaluate; runtime acceptance remains the native x86
fixture. ARM/physical graphics, Secure Boot and a compositor-dependent graphical
greeter are not qualified by this choice. M1 installation targets stay
console-only. Fresh ISO desktop installation, Kiri Shell, preferences and doctor
remain later M2 gates. See the [desktop runbook](../implementation/desktop.md).

[Native acceptance](../../tests/reports/2026-11-09-m2-02-acceptance.md) passes real
password login, offline applications, compositor crash/TTY/password sudo
recovery and reboot with persistent user files. The independent manual-session
and five-minute idle/PAM regression passes; both architectures evaluate and all
four M1 installed-system closures remain identical. Captured startup/first-use
UI follow-ups remain recorded for M2-03.
