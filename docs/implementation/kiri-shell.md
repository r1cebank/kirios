# Kiri Shell development

M2-03 adds a packaged Quickshell background, top bar, clock, lock action and
searchable application launcher to the opt-in desktop.
[Native x86 UEFI acceptance](../../tests/reports/2026-11-09-m2-03-acceptance.md)
passed, including real mouse/keyboard launch, lock/PAM unlock and session/service
cleanup. This does not enable the desktop on the fixed M1 installer targets.

## Session experiences

`quickshell --config kirios ipc call experience set quiet|studio|classic`, or the
Experience row in the controls, selects an experience. `classic` is the
default and the unchanged development style. `experience state` reports the
name, reduced-motion flag, motion budget and whether the controls overlay is
mapped; `dock state` reports pinned, running and focused desktop IDs. The
choice is saved as the `experience` preference and returns after a shell restart,
logout or reboot ([ADR 0027](../adr/0027-saved-experience.md)); reduced motion
lasts for the session. `launcher selected`, `notifications state`, `media state` and `tasks state` report
the themed launcher, the notification history and the active MPRIS player.
Kiri Shell now owns `org.freedesktop.Notifications`; do not enable a second
notification daemon beside it. The shell changes Hyprland gaps, borders, rounding and animation
with a fixed `hyprctl --batch` argument and restores classic with
`hyprctl reload`. See the [slice report](../../tests/reports/2026-11-16-desktop-experience.md).

## Ownership and recovery

The QML lives in `desktop/quickshell/ui/`; `package.nix` exposes it through
`packages.<system>.kirios-shell`. Home Manager installs an immutable named
`quickshell/kirios` configuration and enables one `kirios-shell.service`.
The service follows UWSM's `graphical-session.target`: it starts with login,
stops with logout, refuses a start without a graphical session and limits
repeated failure restarts. The generic `quickshell.service` is disabled and
rejected when Kiri Shell is enabled. There is no `exec-once` copy of the shell.

Super+Space or the top-bar Applications button opens the launcher. Search by
name, generic name or keywords, select with Up/Down, and press Enter or click an
entry. Escape or Close dismisses it. Search text is never a command. The
selected desktop entry is passed as one argument to `uwsm app`, so UWSM owns
its application unit independently of the shell. User-installed desktop files
have the ordinary same-user application trust; nothing here runs as root.

Locking goes through logind and Hypridle to one helper, `kirios-session-lock`
([ADR 0024](../adr/0024-shell-drawn-session-lock.md)). In Quiet and Studio the
shell draws the lock and authenticates with PAM service `kirios-lock`; in
classic, or when the shell does not answer, Hyprlock draws it. The compositor
holds the lock, so a shell crash does not unlock the session; the restarted
shell takes the lock back from `$XDG_RUNTIME_DIR/kirios-session-locked`. If the
shell reaches its restart limit while locked, log in on Ctrl+Alt+F2 and run
`systemctl --user reset-failed kirios-shell.service` then start it.
`lock state` over shell IPC reports engaged, secure, checking and failed. The
launcher overlay itself provides no authentication or session-lock security.

During a running desktop, the account can diagnose and restart the shell:

```sh
systemctl --user status kirios-shell.service
journalctl --user -b -u kirios-shell.service
systemctl --user restart kirios-shell.service
```

An explicit stop remains stopped until the user starts the shell or logs in
again. Super+Enter, Super+E, Super+B and the independent Ctrl+Alt+F2 password
console remain available. After a repeated-failure rate limit, investigate the
journal before `systemctl --user reset-failed kirios-shell.service` and a new
start. Disabling `home-manager.users.<account>.kirios.desktop.shell.enable`
retains Hyprland and the existing app bindings.

Super+Shift+E uses an internal unprivileged helper to call `uwsm stop`. The
pinned UWSM can refuse logout while a portal startup job is pending. Only the
explicit `TransactionIsDestructive` error is retried, at most five attempts
one second apart. Other errors fail immediately with their original status;
exhaustion of that exact conflict submits the fixed upstream
`wayland-session-shutdown.target` with `replace-irreversibly` and `--no-block`,
cancelling blocked startup through UWSM's normal cleanup graph. Submission
failures return nonzero. Hyprland does not forward helper stderr from this
binding; inspect the user manager journal for transaction/cancellation/target
events, or invoke the helper from a recovery terminal for stderr and status. See [ADR 0021](../adr/0021-logout-during-blocked-portal-startup.md).
This helper is a store implementation detail, not another public CLI.

## Assets and state

The original CC0 geometric background and its license ship alongside QML. The
system supplies DejaVu Sans; no image/font download or Git account is needed.
Visuals are replaceable development styling. No logo or final palette is
approved. Background and top bar are instantiated per screen; multi-monitor
interaction and scaling still need runtime qualification beyond the VM fixture.

QML and canonical theme defaults remain immutable. The [M2-04 preference store](preferences.md)
owns `$XDG_CONFIG_HOME/kirios/preferences.json` as an ordinary user file, with shared
Rust validation, atomic CLI updates, an Appearance panel and watched live reload.
Home Manager never manages that editable path. Do not edit the immutable QML
symlink to change runtime appearance.

## Validation

From a synchronized native x86 Linux job, with build outputs outside source:

```sh
nix --extra-experimental-features 'nix-command flakes' build \
  --keep-failed --no-write-lock-file --no-link --print-out-paths -L \
  --max-jobs 1 --cores 4 path:.#checks.x86_64-linux.desktop-shell-vm
```

The instrumented QEMU/KVM guest boots UEFI/Limine, sets its test password only
at runtime, logs in through the product greeter and disables guest networking.
The test exercises actual launcher keyboard input, mapped Foot/Thunar/Firefox,
independent app units, literal no-result input, explicit stop/start, real shell
SIGKILL/restart, logout while portal startup is deliberately held open,
compositor-crash cleanup, plus fresh password login.
Actual framebuffer captures and reviewed small evidence belong in the acceptance
report. Both architectures must evaluate; ARM graphics and physical GPU support
remain separate from this native x86 software-rendering fixture.

See [ADR 0019](../adr/0019-kiri-shell-session-and-launcher.md) for the upstream
service gap, desktop-entry contract and audited watchdog warning decision.
M2-04 adds the separate [preference implementation and persistence gate](preferences.md).
Fresh-ISO desktop installation, Welcome/doctor and Secure Boot remain later gates.
