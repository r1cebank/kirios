# ADR 0021: Logout while portal startup is blocked

Date: 2026-11-10. Status: accepted in the native x86 fixture; see [acceptance](../../tests/reports/2026-11-10-m2-04-acceptance.md).

## Observation

M2-04 validation job `b7984f9db308409faa8018224dc72c7c` passed both-architecture evaluation but failed password-login regression after compositor crash and a fresh login. Immediate product logout exhausted all five retries of `uwsm stop`. Each refusal was `TransactionIsDestructive`: a portal start job conflicted with stopping the compositor. Portal registration remained pending for roughly 50 seconds, so the desktop stayed active instead of returning to authentication. This is an observed failure of the bounded retry policy accepted in ADR 0019, not a preference-file failure.

## Decision

Retain the five guarded retries for a short startup transaction. On exhaustion of that exact error only, the private user-session helper starts the fixed upstream `wayland-session-shutdown.target` with systemd's `replace-irreversibly` job mode and `--no-block`. This cancels conflicting startup work and delegates compositor, app, target and environment cleanup to the existing UWSM unit graph. The request is queued asynchronously because the helper itself belongs to the session being stopped. Its success is a submitted shutdown request; the VM must verify actual cleanup and return to the greeter.

This matches the locked UWSM 0.26.4 units: compositor success/failure, session PID binding and environment cleanup already start the same target with `OnSuccessJobMode`/`OnFailureJobMode=replace-irreversibly`. The target conflicts with graphical-session-pre, graphical-session and XDG autostart; the compositor, envelope and environment units conflict with it and retain their own cleanup/stop timeouts. No custom process-kill loop or second session manager is introduced.

The helper has no caller-selected unit or command, accepts no configuration content, and runs in the desktop user's manager. It adds no privilege, sudo/Polkit rule, root action or public CLI. Any failure other than the exact startup transaction conflict returns its original status immediately. Failure to submit the fixed shutdown target returns nonzero; TTY recovery stays available. Hyprland's exec binding does not forward helper stderr to the journal, so diagnose binding-triggered logout through the user manager's transaction, cancellation and shutdown-target events. Terminal invocation preserves stderr and status.

## Validation gate

Exercise success, transient conflict, unknown failure, exhaustion/fallback and fallback-submission failure with mock argument/status contracts. The actual shell VM must deliberately keep a portal activating for eight seconds, longer than the five-attempt retry window, trigger the product logout binding, observe exactly five journaled transaction refusals, cancellation of the portal pre-start process and completion of the upstream shutdown target and prove shell/app/session cleanup followed by authenticated login. Repeat password-login/compositor-crash/TTY/reboot regression, preference restart/activation/reboot acceptance and manual desktop/idle regression. Evaluate both architectures and preserve the four M1 installed-system paths.

See [shell operations](../implementation/kiri-shell.md) and [M2-04 acceptance](../../tests/reports/2026-11-10-m2-04-acceptance.md).
