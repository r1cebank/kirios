# Multi-year LTS Candidate Evaluation

Date: 2026-11-07. Status: public-source research and Cyberus compatibility
**evaluation passed**. No provider selected, no production input migration,
no candidate build/boot acceptance and no vendor coverage contract established.

## Requirement and recommendation

The user clarified that the upstream support window is too short and requested
multi-year LTS evaluation. [ADR 0010](../../docs/adr/0010-multi-year-support-requirement.md)
and [the comparison/migration plan](../../docs/implementation/lts-evaluation.md)
record the requirement, primary-source references and remaining selection gates.

Recommendation: assess Cyberus Linux 26.05 first because a public source branch
allows evaluation without authenticated vendor access. Determinate Secure
Packages 26.05 remains an alternative. Both publish a May 2031 support horizon;
neither was established to cover the complete KiriOS desktop/game closure.
Vendor entitlements, cost, update access and public redistribution remain open.
No vendor was contacted and no subscription/account was created.
The two published May 2031 support horizons were rechecked against the linked
vendor documentation on November 8, 2026 (Asia/Tokyo).

## Source and environment

Source authority: Mac arm64 workspace above commit `92db4ce`. Native evaluation:
the established CachyOS x86_64 Proxmox/KVM host through the Documents-scoped
remote job workflow. No host settings, daemon cache keys, physical disks or
production inputs were changed.

Candidate: `github:Cyberus-Linux/nixpkgs/f570da55f920270253277e4b75d36d995b453461`
(branch observed as `cyberus-linux-26.05`, commit dated November 6, 2026).
Nix resolved its source NAR hash to
`sha256-DsiIJj786Foejb4lbOeYGAWkc9ryFn8k/W7q0TN/B30=`.

The production `flake.lock` remains unchanged, SHA-256:
`9b0a26060b9d85b58a0665fc61b406027afaf740950ff44263b441a36310e9a6`.
Its Nixpkgs input still points to the prior upstream commit. Keeping this pin is
an evaluation boundary, not a decision to ship past upstream end of support.

## Actual commands and results

Job `90668e386b21445d90b5d792c509c160`, source snapshot
`0573bbf056a7e7b15612b3692d48a32fad3c0ebe8f1db67a4a26bb02606dc123`,
passed with exit 0:

```sh
nix --extra-experimental-features 'nix-command flakes' flake check --no-write-lock-file --no-build --all-systems --override-input nixpkgs github:Cyberus-Linux/nixpkgs/f570da55f920270253277e4b75d36d995b453461 path:.
```

The temporary CLI override evaluated both ISO configurations, all four named
hosts, both architecture package/dev-shell/formatter outputs, and the existing
check derivations/capability assertions. The `--no-build` result is evaluation
only. No Cyberus tool package, ISO or VM result was built or booted.

Job `8bd251ff0a4046eba319072fd1d4e6f8`, snapshot
`2d8c07f5da42bd3e232da9d7ac52f9fda4eee722db862f3b73678f2799055345`,
passed with exit 0:

```sh
python3 scripts/dev/inspect-lts.py
```

The script uses the same immutable CLI override for both installer systems,
collects public package/configuration attributes, and compares lockfile SHA-256
before/after. It does not select the candidate or install a cache. Sanitized
machine-readable results are committed in
[evidence/2026-11-07-lts-inspection.json](evidence/2026-11-07-lts-inspection.json).

| Evaluated attribute | Both Linux architectures |
|---|---|
| Release / KiriOS distro name | 26.05 / KiriOS |
| Stock kernel | 6.18.60 |
| Limine | 12.5.2 |
| Hyprland / UWSM / Quickshell | 0.55.4 / 0.26.4 / 0.3.0 |
| Mesa / PipeWire | 26.1.8 / 1.6.6 |
| NetworkManager / curl | 1.56.0 / 8.23.0 |
| Rust | 1.95.0 |

The x86-only inspection also resolves Steam 1.0.0.85, Gamescope 3.16.23 and
GameMode 1.8.2. Those attributes were gated out on ARM. Attribute/version
availability does not establish runtime operation, driver compatibility or LTS
maintenance coverage. Existing host capability gates remain in effect.

## Trust and provenance findings

The evaluated guest configuration automatically adds the Cyberus substituter
and its public signing key alongside the upstream cache/key; vendor identity is
Cyberus Technology GmbH and the KiriOS product-name override remains effective.
The fixed-source branding module and NixOS module list were inspected. This is a
real migration consideration, not just a different input URL.

The inspector records these **guest configuration values**; it does not apply them
to the Linux host. No credentials were supplied. The public keys are intentionally
included in the small evidence JSON for review.

A temporary `--override-input` also leaves embedded current-lock provenance
inconsistent with the overridden input revision. Therefore this experiment is
not an installer source-authentication pass. A real migration must generate and
review a new lock and update provenance/source-access contracts together.

## Not run and next decision

Determinate compatibility was not evaluated: documented organization entitlement
and authenticated access are not available in this session. No paid service,
source/cache access for anonymous end users, subscription-expiry behavior,
architecture-specific vendor SLA or full desktop support was established.

Next: select/qualify a provider and the covered closure, then perform the reviewed
input/trust migration in ADR 0010's plan. Rerun native checks and UEFI/ISO tests
before resuming M1-03. M1-02's final gate remains incomplete; its separate report
preserves successful no-write evidence and the unsuccessful real-online attempt.
