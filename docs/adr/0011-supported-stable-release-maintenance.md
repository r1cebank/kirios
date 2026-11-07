# ADR 0011: Maintain KiriOS Across Supported Stable NixOS Releases

Date: 2026-11-08. Status: Accepted by the user. Supersedes
[ADR 0010](0010-multi-year-support-requirement.md).

## Context

The user requested multi-year LTS evaluation, then reconsidered whether a fixed
base is necessary for this desktop project. After reviewing the tradeoff, the
user explicitly accepted staying with current stable NixOS and continuing work.
The official download page was checked on November 8 and lists NixOS 26.05.
Its published upstream support window ends December 31, 2026.

## Decision

Continue with the existing pinned upstream NixOS 26.05 and aligned Home Manager
26.05 inputs. Keep deliberate lock updates and qualify successor stable releases
before the current release ends support. Do not migrate to Cyberus or Determinate
or add vendor caches/authentication. Their research remains historical evidence.

KiriOS maintenance spans successive supported upstream releases. Review updates
at least weekly, prioritize urgent security fixes and validate each accepted pin
on Linux. This is a project maintenance policy, not a vendor SLA, scheduled
automation or promise to support an unchanged software closure for five years.
Release transitions require option/release-note review, both-architecture
evaluation, native tests and actual boot/installation/desktop evidence as those
paths become available. Test existing-installation upgrades and mutable state
migrations separately from fresh installations. Preserve stateVersion compatibility
values unless a reviewed state migration specifically requires a change.

## Consequences

Remove the LTS-provider prerequisite and resume M1-02 acceptance on the current
pin. M1-03 and subsequent executor work still depend on preceding gates. Existing
Milestone 0 and M1-01 evidence remains valid for its recorded source. No lock,
provider, host trust setting or Secure Boot policy changes in this decision.

See [the maintenance policy](../implementation/maintenance-model.md),
[source/update procedures](../implementation/sources-and-updates.md),
[official current downloads](https://nixos.org/download/) and
[26.05 support announcement](https://nixos.org/blog/announcements/2026/nixos-2605/).
