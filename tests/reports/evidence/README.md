# Selected Machine-readable Evidence

These small JSON files contain reviewed public observations from the dated
reports, not full logs or release artifacts. Match each result to its recorded
source snapshot; later documentation changes alter the flake source hash.

- [LTS inspection](2026-11-07-lts-inspection.json): immutable candidate, evaluated
  versions, guest cache URLs/public verification keys and unchanged production
  lock digest. Evaluation only; no provider coverage or runtime guarantee.
- [M1-02 no-write ISO](2026-11-07-m1-02-no-write.json): selected successful VM
  observations and disposable disk before/after hashes. The separate failed
  real-online run is described in the report and is not represented as passed.
- [Online diagnostic follow-up](2026-11-08-online-diagnostics.json): failed
  real-online check with per-check statuses and matching disposable-disk hashes
  after clean poweroff; no raw hardware/network diagnostic dump.

Keep raw logs, private connection settings, VM images and ISO files outside Git.

- [Fresh-ISO M2 acceptance](2026-11-14-m2-desktop-iso.json): actual offline desktop install and detached recovery, clean virtual audio, both-architecture checks, console safety regressions, unchanged M1 paths and six original screenshot hashes.

- [M2-04 preference acceptance](2026-11-10-m2-04-acceptance.json): compared runtime/validation sources with identical product code, exact-byte persistence, both-architecture results, unchanged M1 paths and seven original reviewed screenshot hashes.

- [M2-05 Welcome acceptance](2026-11-11-m2-05-acceptance.json): current-source both-architecture evaluation, native UI/persistence and four canonical desktop regressions, actual stdout/schema validation and original screenshot hashes.
