# Runtime preferences and theme tokens

Date: 2026-11-10. M2-04 accepted for the native x86 fixture; see [acceptance and screenshots](../../tests/reports/2026-11-10-m2-04-acceptance.md). See [ADR 0020](../adr/0020-runtime-preferences-and-theme-tokens.md).

## Ownership and supported settings

`desktop/theme/defaults.json` and `tokens.json` are immutable product defaults. The NixOS desktop module installs them under `/etc/xdg/kirios/`; packaged Quickshell uses identical references. Home Manager owns immutable QML and declarative program defaults. It never symlinks or rewrites the user's editable preference file.

Runtime state belongs to the logged-in user at `$XDG_CONFIG_HOME/kirios/preferences.json`, falling back to `$HOME/.config/kirios/preferences.json`. New directories/files use 0700/0600. The shell service initializes only an absent document. Logout, shell restart and activation leave it alone.

| Field | Allowed values | Live effect |
|---|---|---|
| `schemaVersion` | `1` | Complete strict v1 object; not a writable setting |
| `accent` | `blue`, `teal`, `amber` | Shell focus borders, pressed buttons and appearance highlights |
| `wallpaper` | `geometry`, `plain` | Bundled SVG or plain background token |
| `clockVisible` | `true`, `false` | Show/hide panel clock |
| `clockPosition` | `left`, `right` | Move clock within panel |
| `panelPosition` | `top`, `bottom` | Move panel and compositor exclusion zone |
| `desktopLabelVisible` | `true`, `false` | Show/hide wallpaper label and shortcut hint |
| `experience` | `classic`, `quiet`, `studio` | Optional; absent means `classic`. Switch the whole desktop style ([ADR 0027](../adr/0027-saved-experience.md)) |

Use the panel's **Appearance** button, click a setting to cycle its values, and close with the button or Escape. Saves apply immediately without rebuilding or restarting. Errors are displayed in the appearance window. These settings require no sudo, network or Git checkout.

## CLI contract

```sh
kirictl preferences get --json
kirictl preferences init --dry-run --json
kirictl preferences init --json
kirictl preferences set accent teal --dry-run --json
kirictl preferences set accent teal --json
kirictl preferences set clockVisible false --json
kirictl preferences set panelPosition bottom --json
kirictl preferences set experience studio --json
```

`get` reads only. `init` creates defaults only when missing; it preserves any existing file, including invalid/future documents. `set FIELD VALUE` changes one validated field in the latest valid document. `--dry-run` reports the proposed state with no filesystem writes. Flags may appear once each; unsupported arguments are rejected. Human output is formatted JSON; `--json` emits exactly one standard envelope on stdout and no raw diagnostics on stderr.

Successful `data` contains `preferences`, `source` (`user`, `defaults-missing`, `defaults-invalid`), `dryRun` and `changed`. Invalid saved content uses defaults with a warning and is preserved. Exit codes: 0 success/fallback, 2 invalid arguments, 5 invalid saved state or another writer holding the lock, 8 unsafe ownership/path or elevated invocation, 9 filesystem access unavailable. Error envelopes never echo raw file contents or arguments.

Updates serialize through `preferences.lock`, synchronize a fresh 0600 sibling and atomically replace the destination. Cooperating writers preserve independent changes. External editors should use atomic replacement and the same advisory lock if they may race a writer. A process dying before replacement leaves the old complete file; a leftover private temporary file is ignored. Durability across power loss depends on the filesystem honoring file/directory synchronization.

## Missing or corrupt state

Missing/corrupt/future-version data selects safe defaults live. Existing invalid bytes are never overwritten by initialization, activation or UI controls. `set` refuses invalid state. Preserve the file before repairing it, or move it aside and initialize a new document:

```sh
# Run as the desktop user; choose a backup name that does not already exist.
config_base="${XDG_CONFIG_HOME:-$HOME/.config}"
mv -n "$config_base/kirios/preferences.json" "$config_base/kirios/preferences.saved.json"
kirictl preferences init --json
```

Check that the move succeeded before initializing; a preexisting backup is not permission to overwrite it. Keep that backup until the repaired preferences are verified. Permission/ownership/symlink errors are reported separately; repair the actual cause rather than deleting unrelated files. Do not use sudo for preference commands.

## Scope and tests

`Theme.qml` is the shell's token adapter. `Preferences.qml` watches changes with `preload: false` and consumes the shared Rust CLI; the watcher never preloads untrusted file contents. Live theme changes apply to the shell; Hyprland, Hyprlock and Foot use canonical declarative baseline tokens. GTK/Qt integration, arbitrary image import, layout import/export and free widget dragging are future work. No general management/activation API is added.

```sh
cargo test --locked
nix flake check --all-systems --no-build --no-write-lock-file path:.
nix build --no-write-lock-file path:.#checks.x86_64-linux.desktop-preferences-vm
```

Run native commands through [the Mac/Linux workflow](development-workflow.md). The VM uses actual password login, mouse controls, watched CLI writes, corrupt-file preservation, shell restart, a distinct prebuilt integrated activation and Limine UEFI reboot. Its shared-store instrumented fixture is separate from the pending fresh-ISO desktop MVP. ARM is evaluated; ARM graphics remains unqualified.
