# M2-05 Kiri Welcome and local diagnostics

Date: 2026-11-11. Status: accepted for the opt-in native x86 fixture; see [M2-05 acceptance](../../tests/reports/2026-11-11-m2-05-acceptance.md). The fresh-ISO desktop gate remains pending.

## Scope and sequence

1. Add typed read-only `kirictl status` and `doctor` contracts, including explicit unavailable observations and local-only network state. Preserve the existing JSON/error/exit-code contract; reject future fix/apply commands.
2. Add user-owned first-run dismissal under XDG state, separately from appearance preferences. Validate bounded strict state, preserve corrupt/future bytes, support no-write preview, and keep skip/offline paths usable without root, Git or network.
3. Add Kiri Welcome to the existing session-bound Quickshell instance: automatic first-run opening, manual reopening, appearance navigation, diagnostic refresh and finish/skip. No second shell/session owner.
4. Verify contracts locally and through pinned Linux checks, evaluate both architectures and exercise actual password login, offline Welcome controls, persistence, restart/activation/reboot and existing desktop regressions in QEMU/UEFI. Preserve M1 fixed installer closures.
5. Save original screenshots and sanitized evidence; update acceptance and the roadmap only after the native gates pass.

[Visual direction and motion planning](desktop-design.md) may proceed alongside this slice. Complex animated widgets and fresh-ISO desktop acceptance remain separate work.

## Commands and ownership

```sh
kirictl status --json
kirictl doctor --json
kirictl welcome get --json
kirictl welcome dismiss skipped --dry-run --json
kirictl welcome dismiss skipped --json
kirictl welcome dismiss completed --json
```

`status` and `doctor` are read-only Linux commands. A successfully collected
report exits 0 even when observations need review; inspect `healthy` and each
check in `doctor`. Non-Linux hosts return 3. Invalid arguments, including
`--fix`, exit 2. Both commands use the existing JSON envelope and discard raw
subprocess errors. The [status](../../contracts/status.schema.json) and
[doctor](../../contracts/doctor.schema.json) schemas describe successful output.
Nullable fields and `unavailable` mean unknown, never a successful probe.

The report contains architecture, observed NixOS/kernel release and current
system link, EFI/Secure Boot observation, local NetworkManager state, this user's
graphical-session/shell/PipeWire unit states and preference source. It does not
collect SSIDs, addresses, credentials, raw logs or home/Git contents. The fixed
user-manager query uses the caller's own runtime bus, including from a TTY.
`connected-local` describes NetworkManager state and does not test Internet
reachability. An active PipeWire service does not prove audible playback.

The first-run receipt belongs to the desktop user at
`$XDG_STATE_HOME/kirios/welcome.json`, otherwise
`$HOME/.local/state/kirios/welcome.json`. Its strict v1 document contains only
`schemaVersion` and `dismissal` (`skipped` or `completed`). Files are 0600 and the
dedicated directory is 0700 on creation. Home Manager never owns this file.
Missing state is pending; malformed, oversized or future state is pending; the UI shows an explicit warning, preserving all bytes. Symlinks, hard links, wrong owners,
shared-writable dedicated paths, root/elevated calls and relative XDG paths are
refused. The XDG base itself may be a user-chosen symlink, as with preferences.

Dismissal atomically publishes a synchronized create-only receipt. The first
saved choice wins: reopening Welcome and choosing another action preserves the
existing receipt. A competing publication that finds an existing destination gets conflict exit 5;
invalid state also gets 5, unsafe paths 8, other I/O 9. A simultaneous read can
briefly refuse the publisher's two-link staging inode as unsafe; retry after
publication completes. No caller replaces an existing receipt. Preview writes nothing. Interrupted
publication can leave a private temporary file; there is no automatic cleanup or
state repair. Cooperating desktop instances may retry after a creation conflict.

## UI and recovery

Welcome runs within the existing Kiri Shell instance and service. The default
Home Manager option is `kirios.desktop.welcome.enable = true`; disabling it
removes automatic opening and the panel's Welcome button. Disabling the shell
also removes this UI. There is no additional daemon or autostart owner.

First use opens Welcome. Appearance navigates to the existing controls; local
diagnostics can be refreshed. Skip and Finish save the same suppression behavior
with different receipt labels, and work offline. The panel's Welcome button
reopens it after either choice. Close/Escape always closes it for this session
without writing a receipt, including when state is corrupt or inaccessible.
A failed save leaves the window open with a fixed error and this escape route.

The window does not configure accounts, displays, sync, packages or secrets.
Those later workflows remain unimplemented. Development styling is replaceable;
see [the visual design plan](desktop-design.md).
