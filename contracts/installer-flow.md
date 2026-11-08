# Installer State and Review Contract

The complete wizard/executor graph below remains a proposal. M1-03 implements
the read-only v2 plan/preview and in-process review contract described in
[ADR 0012](../docs/adr/0012-install-plan-and-consent.md) and
[the operational contract](../docs/implementation/install-plan.md). No state
transition to `EXECUTE` is implemented. InstallPlan v1 was never accepted by an
installer; v2 replaces that example without a compatibility adapter.

## State graph

`WELCOME -> NETWORK -> PROBE -> TARGET -> LAYOUT -> ACCOUNT -> FEATURES -> PLAN -> CONFIRM -> EXECUTE -> FINISH`

Every pre-confirm state supports BACK. `EXECUTE` only starts from `CONFIRM` with exact matching disk ID and a freshly validated InstallPlan. No destructively mutating callbacks in `WELCOME..PLAN`.

## Transition guards

- `NETWORK -> PROBE`: release metadata and cache available OR user chooses diagnostic-only mode.
- `TARGET -> LAYOUT`: at least one verified safe disk, disk selected explicitly.
- `PLAN -> CONFIRM`: schema valid, release trusted, `disko` plan inspectable, no mounted installer disk.
- `CONFIRM -> EXECUTE`: same by-id identity, serial/model/size and device major:minor; typed erase phrase; executor re-checks target identity.

## Separate concerns

UI owns presentation and redaction; core validator owns schema and cross-arch validation; privileged executor owns Disko/NixOS install; installation journal owns resumability of safe stages. The ISO must retain a shell and network diagnostics even when UI is broken.

## Implemented read-only request boundary

- `kirios-setup --validate-plan FILE [--json]`: bounded v2 parsing, fixed ISO source
  verification, fresh disk matching and preview. JSON envelope v1 embeds plan v2;
  these version numbers describe different contracts.
- `kirios-setup --review-plan FILE`: terminal-only preview and exact typed phrase,
  followed by plan/source/device rereads. One process, one attempt, three monotonic
  minutes. Success checks consent but performs no installation.
- No `--yes`, approval file, token, source URL, arbitrary executable, output path
  or user Nix expression is accepted. JSON previews/fingerprints are not permission.
- `installAllowed` is always false. The future executor must independently own
  authorization, review, serialization and immediate device checks before writes.
