# Preflight Failure Diagnostics Follow-up

Follow-up: [M1-02 acceptance passed](2026-11-08-m1-02-acceptance.md) on 2026-11-08.
The results below describe the earlier recorded snapshot.

Date: 2026-11-08 (Asia/Tokyo). Status: diagnostic harness fix verified in an
actual ISO test; real-online preflight acceptance still **failed**. No base
migration, installation or milestone completion is claimed.

## Scope and implementation

Source checkpoint: `6378f3a` plus the harness/test changes in snapshot
`ba5ffff11c315bc2b96d8a05545ce62646109959b713f0747915a3a07dd0d8c8`.
Mac source authority and the existing Documents-scoped CachyOS x86_64/KVM runner
were used. Production input declarations and `flake.lock` are unchanged.

The ISO console harness now exports available structured observations from an
EXIT trap, parses complete nonzero exit markers, powers off the disposable guest
after a failed check, and records disk hashes before rejecting the run. Failed
checks remain failures. It no longer waits for a success marker after seeing a
nonzero exit. Regression tests cover retaining failed-check JSON and rejecting
incomplete/missing/duplicate diagnostic exports.

## Actual checks

Local command, Mac arm64:

```sh
python3 -m unittest discover -s tests/workflow -v
```

Eight tests discovered: seven passed, one existing Linux-only recovery test
skipped. Both new parser regression tests passed. `git diff --check` passed.

Linux command, job `23b3e5fbf2a440ba8d691a44ac7d7add`:

```sh
python3 scripts/dev/online-preflight.py
```

The helper rebuilt the locked Rust package (ten tests passed), built the actual
ISO and passed the sandbox ISO preflight boot, then ran the real-online check
outside the Nix sandbox. The latter returned job exit 1 and guest-check exit 1,
with evidence retained rather than a misleading success-marker timeout.

- ISO SHA-256: `b6808da9c21f96969d7a27e8263fcb1ae311d518a3e3514e359533659cbb40ec`.
- The ordinary user's architecture, UEFI, embedded metadata, NetworkManager,
  synchronized clock, DNS, cache HTTPS and disk-review checks passed.
- **Only `sourceHttps` failed.** The current result does not distinguish a
  failed source fetch from rejection of its response body; inspect that boundary
  before changing policy or relaxing the check.
- The guest powered off cleanly, QEMU exited successfully and both disposable
  image hashes matched before/after. `installAllowed` remained false.
- Target SHA-256: `07d217ebccc55480b7afa191674ec5da87f2d14efbc04dbc7e40efe345f16776`.
- Sentinel SHA-256: `a99403269203fa0a8670d5796a110899368c29cf2015a2adfd9f267aebede2d3`.

Selected public observations are in
[the evidence JSON](evidence/2026-11-08-online-diagnostics.json). Full raw logs,
ISO and guest diagnostic dumps remain outside Git. No host device was attached.

## Policy and next work

The user subsequently asked whether NixOS is appropriate and whether a fixed
multi-year base is necessary. [The maintenance-model assessment](../../docs/implementation/maintenance-model.md)
recommends considering tested transitions across supported stable releases.
That recommendation is not yet an adopted replacement for ADR 0010. No vendor
build/boot experiment or migration was started in this follow-up.

Next implementation work is to diagnose the source-fetch/response-validation
failure and rerun acceptance under the chosen maintenance policy. M1-03 and
destructive executor work remain unstarted. Secure Boot, physical Wi-Fi,
installation/reboot and ARM runtime qualification remain outside this evidence.
