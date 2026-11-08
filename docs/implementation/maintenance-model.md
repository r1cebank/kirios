# Supported Stable Release Maintenance

Date: 2026-11-08. Status: accepted by the user; [ADR 0011](../adr/0011-supported-stable-release-maintenance.md)
supersedes ADR 0010. Continue with pinned upstream NixOS 26.05 and qualify
successive supported stable releases through tested upgrades.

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

## Adopted default for this desktop project

Maintain KiriOS across supported stable NixOS releases, with planned
release transitions and regression tests. The rationale is that
the Hyprland/graphics/browser/gaming scope makes a desktop-wide five-year freeze
and security-backport commitment a substantial additional responsibility.
Commercial LTS is useful if retaining one base release for years is an actual
requirement and its covered packages, terms and costs fit this project.

The maintenance policy for the upstream-stable approach is:

1. Review dependency/security updates at least weekly, with urgent vulnerability
   fixes handled separately; pin each accepted result. This is a project work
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

The production lock is unchanged and no vendor migration is planned.
[The LTS comparison](lts-evaluation.md) remains historical research. The user
decision removes the provider-selection pause. M1-02 subsequently passed
[actual-ISO acceptance](../../tests/reports/2026-11-08-m1-02-acceptance.md);
M1-03 InstallPlan/consent also passed [native and actual-ISO read-only
acceptance](../../tests/reports/2026-11-08-m1-03-acceptance.md). M1-04 then passed
[native and actual-ISO VM layout acceptance](../../tests/reports/2026-11-08-m1-04-acceptance.md).
M1-05 installation and Limine reboot is next, still using disposable VM disks;
physical/general targets remain disabled.
