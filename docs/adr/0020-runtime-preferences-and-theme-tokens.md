# ADR 0020: User-owned runtime preferences and shared theme tokens

Date: 2026-11-10. Status: accepted for the opt-in native x86 fixture; see [acceptance](../../tests/reports/2026-11-10-m2-04-acceptance.md).

## Context

M2-04 needs live appearance changes that survive Home Manager activation. A managed symlink at the editable path would give the wrong owner to runtime state. QML and command-line writers must share validation and must never interpret configuration as commands.

## Decision

Use the existing Rust library and sole management CLI, `kirictl preferences get|init|set`. Version 1 is a complete, strictly typed object: one of three accent tokens, bundled geometry/plain wallpaper, clock visibility and left/right position, top/bottom panel position, and desktop-label visibility. Unknown fields, duplicate keys, unsupported schema versions, invalid types and documents larger than 16 KiB are invalid. [The schema](../../contracts/preferences.schema.json) defines the document, while the Rust parser enforces the wire contract and bound.

Immutable canonical defaults and tokens live in `desktop/theme/`, installed under `/etc/xdg/kirios/` and alongside immutable QML. Rust embeds the same defaults. Home Manager manages neither `$XDG_CONFIG_HOME/kirios/preferences.json` nor its parent directory. The session service runs an unprivileged, create-only `init` before shell startup; failure cannot prevent the recovery shell from loading safe defaults. An existing document is never reset by initialization or activation.

Use mode 0700 for a new private directory and 0600 for new files. Reject symlinks at the dedicated directory/file/lock paths, hard-linked targets, other owners and group/other writable state. The user may choose a symlinked XDG configuration base. Refuse root or elevated effective-UID invocations rather than creating root-owned preferences through sudo. No preference operation invokes a shell, root helper, network request or system activation.

Writers take a nonblocking advisory `flock` on `preferences.lock`, read the latest valid state, change one allowlisted field, synchronize a fresh sibling file, atomically replace the destination and synchronize the directory. First initialization uses atomic create-if-absent. Lock contention is exit 5 and retryable. `--dry-run` creates no directory, lock or preference file. Independent cooperating field updates are serialized; external editors must cooperate with the same lock for concurrent-write coordination. Same-user malicious processes and deliberately uncooperative editors are outside this boundary.

Reads return canonical defaults for missing, malformed or future-version documents, identify the fallback source and preserve the original bytes. Invalid saved files generate a warning; `set` refuses them with exit 5. Recovery is explicit: preserve the original file outside the editable path, repair it or run create-only initialization, then apply changes. There is no silent migration or destructive reset command.

Quickshell 0.3.0's `FileView` watches both file and parent and reattaches after replacement. It is used only as a watcher with `preload: false` explicitly overriding the upstream eager default: bounded Rust validation owns all untrusted reads. Debounced events run `kirictl preferences get --json`; appearance controls use argument vectors for `set`, with no mutation IPC or arbitrary command strings. A read-only appearance IPC snapshot supports acceptance diagnostics. Actual UI bindings consume the validated state.

One canonical token set feeds shell colors, typography, spacing and panel radius, plus declarative Hyprland/Hyprlock/Foot defaults. Live accent changes currently affect Kiri Shell only. Extending GTK/Qt/greeter/lock/compositor live theming requires separate tested integrations; this slice makes no such claim. Motion remains disabled. Wallpaper import, freely draggable widgets and custom layout files are later extensions, not permissive paths in this schema.

## Validation gate

Require Rust/CLI/schema contracts, both-architecture evaluation, native x86 graphics interaction, repeated external replacement reload, missing/corrupt fallback, exact-byte persistence through shell restart, a distinct integrated Home Manager generation and actual disk-backed UEFI reboot/password login. Re-run shell/login regression and verify the four accepted M1 installed-system closures remain unchanged. Record actual evidence before accepting this ADR.

## Pinned sources inspected

- Quickshell 0.3.0 `src/io/fileview.cpp`: `updateWatchedFiles`, `onWatchedFileChanged` and `onWatchedDirectoryChanged`; the reader is deliberately not used for untrusted preference bytes.
- Quickshell 0.3.0 `src/io/process.hpp` and `datastream.hpp`: `Process`, argument-vector commands and `StdioCollector`.
- Pinned Home Manager module options remain covered by both-architecture evaluation. See [source pins](../implementation/sources-and-updates.md).
