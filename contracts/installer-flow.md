# Installer State and Review Contract

The complete wizard/executor graph below remains a proposal. M1-03 implements
the read-only v2 plan/preview and in-process review contract described in
[ADR 0012](../docs/adr/0012-install-plan-and-consent.md) and
[the operational contract](../docs/implementation/install-plan.md). The full wizard does not reach `EXECUTE`; separate fixed-VM format/install
commands implement the reviewed root operation boundary. InstallPlan v1 was never accepted by an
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

UI owns presentation and redaction; core validator owns schema and cross-arch validation; privileged executor owns Disko/NixOS install; installation journal records diagnostic checkpoints. M1-06 exposes no resume operation. The ISO must retain a shell and network diagnostics even when UI is broken.

## Implemented read-only request boundary

- `kirios-setup --validate-plan FILE [--json]`: bounded v2 parsing, fixed ISO source
  verification, fresh disk matching and preview. JSON envelope v1 embeds plan v2;
  these version numbers describe different contracts.
- `kirios-setup --review-plan FILE`: terminal-only preview and exact typed phrase,
  followed by plan/source/device rereads. One process, one attempt, three monotonic
  minutes. Success checks consent but performs no installation.
- No `--yes`, approval file, token, source URL, arbitrary executable, output path
  or user Nix expression is accepted. JSON previews/fingerprints are not permission.
- `installAllowed` is always false. The separate executor must independently own
  authorization, review, serialization and immediate device checks before writes.

## Implemented fixed-VM operation boundary

- `kirios-setup --format-vm-plan FILE`: M1-04 layout-only operation; no OS.
- `kirios-setup --install-vm-plan FILE`: M1-05 fixed-profile installation with
  [accepted VM evidence](../tests/reports/2026-11-08-m1-05-acceptance.md); see [ADR 0014](../docs/adr/0014-offline-fixed-vm-installation.md)
  and [the VM installation contract](../docs/implementation/vm-installation.md).
- Both use private no-argument root helpers. Bounded plan bytes cross stdin;
  consent and hidden credential input use the original controlling terminal.
- Root checks live ISO/caller/architecture, serial/model/size/address/by-id,
  empty/nonmounted layout, full source and script fingerprints, exact phrase,
  timed immutable review, shared exclusive lock and per-boot attempt marker.
- Installation additionally rejects account choices outside the prebuilt profile,
  verifies complete target closures before review and binds the install script
  hash in the `INSTALL-VM` phrase. It does not consume old review output as consent.
- No `--yes`, JSON execution, arbitrary target/source/command/Nix or password field
  is accepted. Credentials use hidden terminal input and anonymous pipe only.
- Existing exit codes 2–11 remain; installation-stage failure is exit 12,
  `E_INSTALL_FAILED`. Success is human output after layout, profiles, credentials
  and Limine checks; it never automatically reboots or retries formatting.
- The normal diagnostics menu remains no-write. No general target wizard,
  physical/ARM installation, encryption or durable resume is claimed here.

## M1-06 journal contract (fixed-VM acceptance passed)

See [native/actual-ISO evidence](../tests/reports/2026-11-08-m1-06-acceptance.md).

The fixed VM install operation appends root-only JSON Lines records to
`/run/kirios-installer/install-journal.jsonl`. The strict record model permits
only `schemaVersion: 1`, sequential `sequence`, a compiled `stage` enum and
optional `binding`, `filesystems`, `errorExit`. Binding contains only verified
plan/source/lock/format-script/install-script hashes; filesystems contains only
ESP/root UUIDs; errors contain only a numeric exit code. Unknown fields, raw
diagnostics, account fields and credentials are rejected. The file is bounded
to 64 KiB and 256 records, owned by root, mode 0600, one link and no symlink.
Executor validation or append failure returns exit 13, `E_JOURNAL_INVALID`.
A persistence failure inside the fixed installation script instead propagates
through the existing stage-failure exit 12. Either stops the operation; an
error after writes never makes a partial layout safe to retry.

After mount validation, fixed-script checkpoints are atomically persisted to
target `/var/lib/kirios/install-journal.jsonl`. Target `installation-verified`
precedes cleanup; runtime `completed` additionally requires successful cleanup.
See [ADR 0015](../docs/adr/0015-install-journal-and-fail-closed-recovery.md) for
the stage meanings and power-cut boundary. No raw log is part of this export.

There is no automatic or caller-selected resume. Partial disks remain refused
after reboot; a journal is diagnostic evidence rather than execution authority.
Read-only retrieval independently verifies disk/filesystem identity and source.
Keep the partial image for diagnosis and use a new blank disposable image for
another confirmed installation. General resume remains a separate future gate.
