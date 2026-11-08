# ADR 0012: Versioned VM InstallPlan and In-Process Consent

Date: 2026-11-08. Status: accepted for M1-03 implementation.

## Context

The supplied InstallPlan v1 is an unimplemented proposal. It permits abbreviated
Git revisions, incomplete disk identity and features not yet implemented. The
Mac/Linux workflow intentionally tests source snapshots that can include
uncommitted changes; a Git commit alone cannot identify their exact contents.
Disko and a privileged executor have not been implemented.

## Decision

Replace the unused proposal with InstallPlan v2. Identify the development source
by its complete SHA-256 NAR hash plus the exact lockfile SHA-256. Embed that source
tree in the live ISO and independently hash it before plan validation. Compare
against build-time ISO metadata, never an expected hash supplied by the plan.
This verifies the development snapshot within the ISO trust boundary. It is not
a signed release, target closure check or Secure Boot trust chain. Signed
manifests are not accepted by this protocol.

Require disk by-id, model, serial and size. Keep fresh kernel path and major:minor
in the observation rather than portable plan data. Reject mounted/live/held,
removable, ambiguous or unidentified devices using the shared probe. Limit plans
to VM profiles with matching architectures, UEFI, a provisional GPT + 1 GiB FAT32
ESP + remaining Btrfs layout and no encryption or optional features. ARM plan
syntax is tested; runtime review is restricted to the qualified x86_64 KVM path.
Locale/timezone choices are an explicit small allowlist for this first slice.

Canonicalization is the compact serde serialization of the validated typed v2
struct in declared field order, with no floats, optional fields or maps. The wire
format also rejects duplicate keys and all floating-point/exponent numbers;
these lexical restrictions supplement JSON Schema's data-model validation. Hash it
with the `kirios-install-plan-v2` domain prefix and a zero byte. Whitespace and
input key order do not change identity; duplicate/unknown fields are rejected.
Any future field or canonicalization change requires a schema/protocol version.

Consent lives only in one non-cloneable, non-deserializable Rust review session.
Display full plan and device-observation fingerprints, target identity, proposed
layout and data-loss warning. Require `ERASE <by-id basename> <full plan hash>`
exactly, within three monotonic minutes. Consume the session on every attempt.
After input, reread the bounded plan and collect source/device observations again;
reject semantic mutation, replaced or newly unsafe devices, stale sessions and
wrong phrases. Fingerprints and JSON previews are public diagnostic data, not
bearer tokens. Every result remains `installAllowed: false`.

## Consequences

No v1 compatibility adapter or migration is needed: no installer accepted v1.
The read-only CLI can exercise the complete review protocol before wizard or
executor integration. Test fixtures and the independent JSON Schema must agree
with the Rust parser and semantic restrictions. No passwords appear in a plan.

M1-04 must independently enforce this protocol at the privilege boundary, add
exclusive execution and final device checks, and validate the actual Disko diff.
This work does not resolve the race between a last observation and future disk
opening/writes; it must not be cited as evidence for physical-disk safety.
