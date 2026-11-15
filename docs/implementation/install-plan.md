# InstallPlan and Consent: M1-03

Date: 2026-11-08. Status: **M1-03 passed for the read-only x86_64 KVM/UEFI slice**.
Native checks and actual-ISO consent/failure tests pass with unchanged complete
disk hashes. See [acceptance evidence](../../tests/reports/2026-11-08-m1-03-acceptance.md).
Scope: read-only validation, preview and in-process consent checking. No Disko,
partitioning, mounting, target evaluation or installation is implemented here.

## Implementation plan

The requirements come from [03: Proposed UI screens and validation; Disk path
protection](../03-iso-and-installer.md), [16: Interface-first
contracts](../16-agent-workflow.md) and [the M1 contract gaps](backlog.md).

1. Replace the unimplemented v1 proposal with a strict v2 schema and fixtures.
   Require complete source hashes and disk identity. Restrict this first path to
   VM profiles, UEFI, unencrypted single-disk Btrfs and implemented features.
   Version and document the material decisions in ADR 0012.
2. Embed the development source tree in the ISO. Hash its complete NAR using the
   pinned Nix executable and compare with the ISO metadata. Verify lock bytes and
   input revisions before accepting a plan's source identity. Accept no alternate
   URLs, source paths, Nix expressions or release manifests in the plan.
3. Add a shared Rust validator and deterministic preview/fingerprints. Resolve the
   selected by-id link through fresh hardware observations, require exact model,
   serial and size, and retain the kernel device path and major:minor separately.
4. Add a non-serializable, single-use review session with a monotonic three-minute
   expiry. Require exact typed consent and terminal input. Repeat source, plan and
   device validation after consent. Keep `installAllowed: false` in all results.
5. Expose bounded `kirios-setup --validate-plan FILE [--json]` and interactive
   `--review-plan FILE`. Keep the existing diagnostics menu. Add adversarial Rust,
   CLI and independent schema/fixture tests before any wizard integration.
6. Run native Linux checks and boot the actual ISO with disposable target/sentinel
   images. Exercise real validation, wrong/correct consent and changed plan/disk
   rejection; compare complete before/after disk hashes. Record exact evidence
   and update the roadmap only after this gate passes.

## Separate execution boundary

No preview, fingerprint, consent result or JSON file is an authorization token.
[M1-04](vm-layout.md) implements a new review inside a narrowly privileged fixed-VM
executor, validates bounded plan bytes itself, serializes execution, rechecks
device identity directly before writes and shows the exact pinned Disko script. An unprivileged
frontend must not turn this read-only check into root authorization.

The initial executor request is limited to the versioned typed plan, with no
caller-supplied commands, output paths, scripts or Nix expressions. Caller/TTY
authorization, an exclusive root-owned lock and fixed executable paths are part
of that VM boundary. M1-05 must add protected runtime credential input before OS
installation; formatting collects no credentials.
Failed or interrupted formatting must never be retried automatically.

Physical hardware, encryption, desktop/features, signed releases,
installation and recovery remain separate gates. No new physical-host facts are
needed for this VM-only work.

## Read-only interface and limits

```text
kirios-setup --validate-plan FILE [--json]
kirios-setup --review-plan FILE
```

The input must be a regular file of at most 32 KiB. Symlinks, FIFOs, duplicate or
unknown fields, floating-point numbers and unimplemented choices are rejected.
`--validate-plan` reads it once, verifies the fixed ISO source tree and lock, then
matches a fresh hardware observation. It emits the full typed plan, disk and
partition observations, data-loss warning, proposed layout, full fingerprints and
confirmation phrase. JSON emits one envelope on stdout and no diagnostics on
stderr. A successful preview grants no permission.

`--review-plan` requires terminal stdin/stdout. It holds one private in-memory
session and accepts exactly `ERASE <by-id basename> <full plan SHA-256>`, with only
the terminal line ending removed. Enter cancels. Consent expires after three
monotonic minutes even if the process is still waiting for input. Each attempt
consumes the session. After input it rereads the plan and repeats source/device
observations; semantic plan changes, readdressed/replaced disks, partition or
filesystem changes and new mounts/holders invalidate the review. Equivalent JSON
key ordering/whitespace preserves plan identity. No approval token is written or
accepted. The terminal path emits a human result, never a reusable credential.

| Exit | Error / meaning |
|---|---|
| 0 | Read-only preview or consent check passed; `installAllowed` is false |
| 2 | `E_ARGUMENTS`: unsupported argument combination |
| 3 | `E_UNSUPPORTED`: runtime platform outside the qualified review path |
| 5 | `E_DISK_CHANGED`: missing, ambiguous, unsafe or changed disk observation |
| 7 | `E_CONFIRMATION_REQUIRED`: non-terminal, wrong/canceled/expired consent or changed plan |
| 8 | `E_PLAN_INVALID` or `E_SOURCE_INVALID`: malformed/unsupported plan or mismatched trusted source |
| 9 | `E_PROBE_UNAVAILABLE`: hardware observation backend failed |

The initial contract accepts `vm-test`/x86_64 and `arm-vm`/aarch64 syntax, but live
review supports matching native x86_64/aarch64 KVM with UEFI under
[ADR 0016](../adr/0016-native-arm-fixed-vm-installer.md). ARM end-to-end acceptance
is tracked separately in [the ARM report](../../tests/reports/2026-11-08-m1-07-acceptance.md).
Enabled Secure Boot is rejected; an
unprivileged `unknown` observation permits read-only review and does not establish
Secure Boot compatibility. The ISO itself requires Secure Boot disabled.
The additive fixed desktop contract under
[ADR 0023](../adr/0023-fixed-desktop-installation-media.md) accepts exactly
`vm-desktop` / `x86_64-linux` / `features.desktop=true`. Both console profiles
require `features.desktop=false`. Each image's root executor rejects a plan for
the other immutable media profile before credentials or consent; read-only
syntax validation alone never enables installation. Fresh-ISO desktop runtime
qualification is tracked in [the integration plan](desktop-iso.md).
Physical profiles, LUKS, developer and gaming remain rejected. The only locale
is `en_US.UTF-8`; timezones are `UTC` and `Asia/Tokyo`. Username/hostname rules are
bounded and reserve system names; M1-05 must also validate the generated target's
account namespace before provisioning.

Plan v2, preview envelope v1 and the existing diagnostic envelope v1 are separate
contracts. Preview schema references resolve through local URNs. The shared
fixture catalog is tested by Rust and independent Python JSON Schema plus strict
wire parsing. A frozen fingerprint vector documents the versioned serialization.
Fixtures use public synthetic identities/hashes and are not trusted install plans.

The full source check uses the pinned Nix executable's offline `hash path --type
sha256 --sri` against `/etc/kirios/install-source`, which resolves to the immutable
ISO source in `/nix/store`. The source's lock bytes must equal the embedded lock;
metadata also checks the exact lock SHA-256 and input commits. User Nix config is
cleared for hashing. No user-selected source path/URL is evaluated or fetched.
This verifies the development snapshot within the ISO's trust boundary, not a
signed release, target build closure, network readiness or Secure Boot chain.

## Linux acceptance commands

Use the standard Documents-scoped [remote workflow](development-workflow.md).
First run pinned formatting and retrieve/review any generated correction. Then
sync the corrected Mac source and run a fresh job:

```sh
export CARGO_TARGET_DIR="$TMPDIR/cargo-target"
nix --extra-experimental-features 'nix-command flakes' develop --no-write-lock-file path:. --command cargo clippy --locked --all-targets -- -D warnings
nix --extra-experimental-features 'nix-command flakes' develop --no-write-lock-file path:. --command cargo test --locked
nix --extra-experimental-features 'nix-command flakes' flake check --no-write-lock-file --no-build --all-systems path:.
nix --extra-experimental-features 'nix-command flakes' build --no-write-lock-file --no-link --print-out-paths -L path:.#checks.x86_64-linux.format path:.#checks.x86_64-linux.evaluation path:.#checks.x86_64-linux.workflow path:.#checks.x86_64-linux.install-plan-contracts path:.#checks.x86_64-linux.installer-plan
```

The plan ISO scenario also runs the existing no-write preflight/sentinel checks.
It constructs a v2 fixture tied to that ISO's source metadata, validates it as the
ordinary live user, and exercises terminal wrong/correct phrases, non-terminal
refusal, a valid-field change after preview, a selected alias redirected to the
mounted sentinel, and a source-hash mismatch. Only the root test harness changes
the temporary guest alias; product commands are unprivileged. The original alias
is restored. Complete raw target/sentinel image hashes must match after poweroff.
Schema validation and exact failure exit codes are required before acceptance.
Expired sessions and additional device/partition/source mutations are unit
cases; the ISO test does not pretend to replace disks physically or test expiry
by waiting three minutes.
