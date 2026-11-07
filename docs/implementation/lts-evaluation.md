# Multi-year Support Evaluation

Reviewed: 2026-11-07; support horizons rechecked 2026-11-08 (Asia/Tokyo).
The user clarified that the problem is the short support
window, and requested evaluation of multi-year LTS. Provider selection and a
production input migration remain pending. Production input declarations and
the lockfile remain unchanged by this evaluation.

On November 8 the user questioned whether a fixed multi-year base is needed for
this NixOS desktop. [The maintenance-model reassessment](maintenance-model.md)
recommends considering tested upgrades across supported upstream stable releases.
That recommendation is pending a policy decision; it does not adopt a vendor or
silently revoke ADR 0010. The candidate comparison below addresses the narrower
requirement of retaining one maintained base release for years.

## Recommendation

Evaluate **Cyberus Linux 26.05 LTS first** for KiriOS. Its public source branch
makes a compatibility experiment possible without introducing authenticated
package access into the public project's workflow. Keep **Determinate Secure
Packages 26.05 LTS** as the commercial alternative. This is an engineering
recommendation for evaluation, not a finding that either supplier supports the
entire KiriOS desktop or grants a particular redistribution/SLA arrangement.

The version number can remain 26.05 while the maintenance provider changes.
Changing to an older upstream release would not extend support. NixOS 26.05 was
released May 30, 2026 and receives upstream fixes through December 31, 2026;
25.11 stopped receiving upstream security updates after June 30, 2026.
Source: [official NixOS release announcement](https://nixos.org/blog/announcements/2026/nixos-2605/).

| Candidate | Published support horizon | Access and scope | KiriOS assessment |
|---|---|---|---|
| Upstream NixOS 26.05 | December 31, 2026 | Existing public input | Insufficient for the requested multi-year fixed base |
| Cyberus Linux 26.05 | May 2031 | Public source/channel; commercial package-specific support | Preferred first compatibility candidate; desktop coverage and terms unresolved |
| Determinate Secure Packages 26.05 | May 2031; optional extended support | Organization entitlement, Determinate Nix and FlakeHub authentication; curated coverage | Viable alternative if access, cost and covered closure are acceptable |

Cyberus documents a five-year product, freely available packages and an SLA
agreement tailored to the customer's package set. Its product page distinguishes
release-small from an extended package set. These statements do not establish
Hyprland, Quickshell, Mesa, Steam, NVIDIA or Home Manager coverage for KiriOS.
Sources: [Cyberus documentation](https://docs.cyberus-linux.com/),
[product scope](https://www.cyberus-technology.de/cyberus-linux),
[26.05 release and maintenance approach](https://www.cyberus-technology.de/post/announcing-ctrl-os-26-05-fast-security-patches-and-long-term-stability).

Determinate lists both Linux architectures and a baseline NixOS package subset;
packages outside its curated set may evaluate/build without receiving its
maintenance coverage. Its documentation requires organization access,
Determinate Nix and authenticated FlakeHub access. Pricing, redistribution rights
for this public distribution and the exact covered desktop closure were not
established by this review. Sources:
[distributions, requirements and package inclusion](https://docs.determinate.systems/secure-packages/),
[LTS announcement](https://determinate.systems/blog/determinate-secure-packages-lts/).

## Concrete public-source inspection

The canonical Cyberus package fork is
[`Cyberus-Linux/nixpkgs`](https://github.com/Cyberus-Linux/nixpkgs), branch
`cyberus-linux-26.05`. Inspection fixed the candidate to immutable commit
`f570da55f920270253277e4b75d36d995b453461`, committed November 6, 2026.
This candidate is recorded for reproducibility, not selected as the project pin.
The similarly named `Cyberus-Linux/Cyberus-Linux` repository is an issue entry
point, not the Nixpkgs source tree.

Its flake retains the upstream `lib.nixosSystem` and `legacyPackages` interfaces.
`nixos/release-small.nix` names both Linux architectures, but its server-oriented
jobset is not a support contract for a desktop. Source inspection is separate
from native compilation, boot testing and a supplier's maintenance commitment.

The fork automatically imports `cyberus-linux/modules/branding.nix` through its
NixOS module list. That module adds its vendor binary cache/public signing key
and default vendor/channel identity. A migration therefore changes the guest's
cache trust as well as source provenance. No vendor cache or key was installed
on the Linux builder during this evaluation. Existing KiriOS brand overrides
must remain intentional while preserving accurate supplier provenance.
Sources: [fixed flake](https://github.com/Cyberus-Linux/nixpkgs/blob/f570da55f920270253277e4b75d36d995b453461/flake.nix),
[branding/trust module](https://github.com/Cyberus-Linux/nixpkgs/blob/f570da55f920270253277e4b75d36d995b453461/cyberus-linux/modules/branding.nix),
[module list](https://github.com/Cyberus-Linux/nixpkgs/blob/f570da55f920270253277e4b75d36d995b453461/nixos/modules/module-list.nix).

## Coverage required before selecting a provider

| Component | Required finding |
|---|---|
| Kernel, firmware, glibc, systemd, networking, TLS, installer tools | Supported versions, security fixes, both-architecture coverage and update mechanism |
| GRUB live boot, installed Limine, Disko | Exact packages/layout integration supported or explicitly maintained by KiriOS |
| Home Manager and Rust application dependencies | Named maintenance owner; a vendor Nixpkgs pin does not itself extend separate input/crate support |
| Hyprland/UWSM/Quickshell, Wayland, Mesa, Qt, portals/audio | Covered dependency closure or an explicit separately maintained desktop policy |
| Browser and proprietary GPU/game components | Supported update policy and hardware compatibility; no five-year version freeze assumption |
| Public source/ISO and user rebuilds | Source/license obligations, cache access, redistribution and entitlement rules, including after subscription expiry |
| Both architectures | Evaluate/build/boot evidence and supplier coverage; keep ARM runtime qualification separate |

No public pricing or KiriOS-specific coverage commitment was verified. No sales
form, email or support request was submitted, and no account/subscription was
created. Provider contact and any commercial commitment are separate user actions.

## Migration plan after selection

1. Record the selected provider, covered package closure, support end date,
   update owner, redistribution model and exceptions in an accepted ADR.
2. Review the precise immutable input and hashes. Generate a new lock only in
   an isolated Linux job; retrieve/review it on Mac. Keep the old pin in Git.
   Home Manager/Disko remain separate reviewed dependencies; inspect follows
   relationships and every affected module option.
3. Review guest binary-cache keys and authentication requirements. Keep all
   credentials outside source, ISO, Nix strings/store and logs. Do not change the
   builder's daemon trust simply to perform an evaluation.
4. Update installer provenance and validation together. The current metadata
   assumes Git revisions and the current lock digest. A vendor tarball may not
   expose `input.rev`; do not loosen validation to bypass this. Bind the actual
   provider/input identity, immutable content hash and reviewed lock. Keep
   source/cache access probes aligned with the selected source.
5. Evaluate both architectures/all named hosts and negative capability gates;
   build the native tools/checks. Rerun real Limine UEFI boot/reboot and the actual
   ISO rescue/preflight checks, including real online failure diagnostics and
   unchanged disposable disk hashes. No physical disk is needed.
6. Resume M1-03 only with the qualified baseline. Retain the existing
   `system.stateVersion` compatibility values unless a separate state migration
   justifies changing them; a release upgrade is not a stateVersion upgrade.

LTS still needs reviewed security pin updates and regression testing. An old
immutable pin, a stock/LTS kernel or reproducible build alone does not extend
maintenance of all user-space packages. KiriOS must not advertise whole-system
support through 2031 until the covered closure and remaining ownership are known.

## Evaluation evidence

See [the dated LTS report](../../tests/reports/2026-11-07-lts-evaluation.md) for
actual commands, immutable source revision, observations and unrun checks.
