# ADR 0010: Require a Multi-year Maintained Base

Date: 2026-11-07.
Status: Superseded on 2026-11-08 by [ADR 0011](0011-supported-stable-release-maintenance.md).
The following records the earlier decision; the user now chooses supported
upstream stable releases with tested upgrades.

## Context

The initial NixOS 26.05 pin has working foundation/ISO evidence, but upstream
maintenance ends December 31, 2026. The user explicitly clarified that this
support window is too short and requested evaluation of multi-year LTS.
An older upstream release does not address the requirement.

## Decision

Treat multi-year maintained-base selection as a prerequisite to further installer
execution work. Preserve the current source/lock and evidence during evaluation.
Assess Cyberus Linux 26.05 and Determinate Secure Packages 26.05, both documenting
support through May 2031. Prefer a public-source Cyberus compatibility evaluation
first; this is not production adoption or an assertion of desktop-wide coverage.

Choose a provider only with explicit package/support ownership, access and
redistribution terms. A fixed input or LTS kernel alone is insufficient. Do not
infer coverage for Home Manager, the desktop/game stack or project Rust crates
from the base supplier's support dates. Keep Secure Boot qualification separate.

## Consequences

M0/M1-01 reports remain historical facts for their recorded upstream pin.
M1-02 implementation and partial tests are preserved; its final acceptance is
paused for this support decision. Migration requires a reviewed lock, provenance
contract/cache-trust review, both-architecture evaluation and native/UEFI tests.
No host configuration, signing key, source pin or subscription is changed by
this ADR. See [the evaluation and migration plan](../implementation/lts-evaluation.md)
and [dated evidence](../../tests/reports/2026-11-07-lts-evaluation.md).
