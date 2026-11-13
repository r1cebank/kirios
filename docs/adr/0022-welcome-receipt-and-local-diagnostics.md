# ADR 0022: Welcome receipt and local diagnostics

Date: 2026-11-11. Status: accepted for the native x86 fixture; see [acceptance](../../tests/reports/2026-11-11-m2-05-acceptance.md).

## Decision

Implement the M2-05 Welcome subset in the existing session-bound Quickshell
instance. Use `kirictl status` and `doctor` for typed read-only local observations,
and a separate user-owned XDG state receipt for first-run dismissal. The broader
CLI proposal and illustrative status example do not authorize invented profile,
generation, sync or performance values. Replace that example with observed and
explicitly nullable fields; publish schemas for the implemented subset.

The receipt records the first successful Skip or Finish, with identical
suppression semantics. Create-only atomic publication preserves an existing
receipt and prevents last-writer replacement between first-run sessions. Invalid
or future state is preserved. Close/Escape always permits continuing without a
write. Appearance preferences retain their separate strict v1 schema and owner.

Diagnostic collection grants no write authority and performs no external network
request. Service queries address only the calling user's manager and fixed units;
unavailable state stays unknown. A successful diagnostic report may contain
warnings and `healthy: false` while exiting 0. Root can read system observations
but cannot initialize or dismiss user Welcome or preferences. No sudo/Polkit API,
service activation, shell-string execution or new session manager is introduced.

## Qualification

Require CLI/unsafe-state contracts, both-architecture evaluation and actual
offline password login with automatic Welcome, mouse navigation/Skip/Finish,
read-only diagnostic observations, exact-byte receipt/preference persistence
through shell restart, integrated activation and boot-ID-verified UEFI reboot.
Exercise invalid/future state, failed-save preservation and Escape, manual
reopening, logout and the existing desktop regressions. Preserve accepted M1
installed-system paths. The fresh-ISO desktop MVP remains a separate gate.

See the [implementation and recovery runbook](../implementation/welcome.md).
