# Maintenance Model Reassessment

Date: 2026-11-08. Status: recommendation for discussion, not an adopted policy
or replacement of ADR 0010. The user asked whether NixOS's short support window
makes it unsuitable and whether support matters with Nix's system model.

## Assessment

NixOS remains a strong architectural fit for KiriOS's declared configuration,
integrated Home Manager, reproducible input selection and generation recovery.
Its short release support window requires ongoing upgrades; it does not by itself
establish poor maintenance. The official 26.05 announcement promises fixes until
December 31, 2026. Keeping that release indefinitely is not a supported strategy.

Pinning records the selected software; it does not keep that software secure.
Fixes require reviewed input updates, rebuilding and deploying the new generation.
Rebuilding an unchanged lock does not opt into newer upstream input revisions.
Package isolation and rollback help manage updates, but do not patch old code,
sandbox every application or reverse changes to mutable user/service data.

These properties are documented in the primary sources:

- [NixOS 26.05 maintenance window](https://nixos.org/blog/announcements/2026/nixos-2605/).
- [Nix's package/system model and generation rollback](https://nixos.org/guides/how-nix-works/).
- [Explicit flake input updates](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-flake-update.html).
- [NixOS upgrade and service migration guidance](https://nixos.org/manual/nixos/stable/).
- [State compatibility is separate from release selection](https://wiki.nixos.org/wiki/FAQ/When_do_I_update_stateVersion).

## Proposed default for this desktop project

Prefer maintaining KiriOS across supported stable NixOS releases, with planned
release transitions and regression tests. This is an engineering recommendation:
the Hyprland/graphics/browser/gaming scope makes a desktop-wide five-year freeze
and security-backport commitment a substantial additional responsibility.
Commercial LTS is useful if retaining one base release for years is an actual
requirement and its covered packages, terms and costs fit this project.

A proposed maintenance contract for the upstream-stable approach is:

1. Review dependency/security updates at least weekly, with urgent vulnerability
   fixes handled separately; pin each accepted result. This is a proposed work
   cadence, not an SLA or an automation already configured.
2. Qualify successor stable releases before the current release's end of support.
   Keep Home Manager aligned; review other inputs and application dependencies
   separately. Record release notes and state migrations.
3. Build and test on Linux: both-architecture evaluation, native contracts and
   actual UEFI/ISO tests, then install/reboot/desktop gates once implemented.
   Test upgrades of existing installations in addition to fresh installations.
4. Offer users reviewed KiriOS updates with failure diagnostics, retained working
   generations and tested recovery. Keep user data backups separate. This update
   UX remains future implementation, not a present capability.
5. Publish the supported KiriOS releases and upstream base window. Never promise
   multi-year support for a fixed software closure without a maintenance owner.

The product can have a multi-year maintenance plan while its underlying NixOS
release advances. This approach needs active project ownership; it cannot deliver
an install-and-ignore system for years. If avoiding release transitions is the
primary requirement, select a qualified commercial NixOS LTS provider or assess
a different distribution before expanding the installer.

## Effect on current work

No baseline or support decision changes as a result of this assessment alone.
The production lock is unchanged; Cyberus compatibility evidence remains useful
but is not a migration decision. [ADR 0010](../adr/0010-multi-year-support-requirement.md)
and [the LTS comparison](lts-evaluation.md) remain available for an explicit
choice. Defer provider-specific production changes while this policy is under
discussion. Read-only preflight diagnosis remains useful under either approach;
partitioning/executor work still waits for the preceding acceptance gates.
