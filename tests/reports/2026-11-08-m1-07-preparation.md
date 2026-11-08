# M1-07: ARM64 console preparation

Date: 2026-11-08. Status: **preparation implemented; ARM acceptance not run**.
M1-07 remains unchecked. No native ARM64 Linux runner has been provided.

## Implementation and limits

[The ARM runbook](../../docs/implementation/arm-installer.md) records the
qualification sequence. ARM ISO metadata now uses
`M1-07-arm-console-unqualified`; the Rust validator binds stages to architectures.
ISO help/banner and compile-time-capability-aware Kiri Setup help distinguish
diagnostics from the accepted x86 installation path. ARM format/install scripts
remain absent, the root helper's x86 guard remains, and the installed-target
module still rejects ARM. Live plan validation/review also remains x86-only;
ARM syntax fixtures do not qualify runtime review.

`checks.aarch64-linux.installer-iso-boot` prepares a native ARM64 Linux/KVM
diskless actual-ISO check: QEMU virt, pinned AAVMF, private variables,
`BOOTAA64.EFI`, read-only virtio-SCSI CD-ROM and ttyAMA0. The shared harness
rejects nonnative runners and ARM disk scenarios before output/VM creation.
The workflow doctor selects architecture-appropriate native QEMU; ARM command
selection/QMP-negative coverage is mocked. Real x86 doctor/KVM still passes.

No ARM write path, installed ARM profile, desktop, Secure Boot trust chain,
dependency update or new privilege authorization was introduced. Upstream live
console users retain passwordless sudo and can invoke rescue tools manually.
All VM work in this slice is diskless: no physical or disposable target disk
is modified. The x86 installed-system/failure acceptance remains the separate
[M1-06 report](2026-11-08-m1-06-acceptance.md), not a new install claim here.

## Source and environment

Base Git revision: `522484f`. Final validation job:
`f17e94df05cd4c18b8ca6ee57c994e90`, passed/exit 0, 09:43:48–09:51:27 UTC.
Snapshot: `8003e6634edbf273bb9a6ed4085a2e552a98794b4839e49e42a2a2c32b04fa07`.
Measured complete source NAR: `sha256-bdLch/ek9mb2JvaCyCy2VFGjMe7sapG0md0IieRfb0Q=`.
The final source/artifact identities and results are recorded in
[selected evidence](evidence/2026-11-08-m1-07-preparation.json).
Later report/status/evidence edits change the source NAR; this report identifies
the tested precommit snapshot rather than claiming a byte-identical final tree.

`flake.lock` and `Cargo.lock` are unchanged. Production lock SHA-256:
`9b0a26060b9d85b58a0665fc61b406027afaf740950ff44263b441a36310e9a6`.
Nixpkgs/NixOS 26.05: `c56a87d8e41ce69bd2af57eb35dcc117a9dfca33`;
Home Manager 26.05: `24f2190587513b9c2f73db112a17844ae912d965`;
Disko: `cedd626e11b635470fa6f9fdb8ad79b0075dd7f9`.

Mac source/Git authority and Documents-scoped snapshots/jobs are preserved.
The real runner is the authorized CachyOS x86_64 Proxmox VM, Nix 2.35.4.
The host-installed doctor QEMU reports 11.0.3; the Nix smoke check uses pinned
QEMU/firmware instead. Native Rust/Cargo 1.95.0 uses the locked development shell.
No GitHub/ARM CI execution or publication is claimed.

## Validation

The final job executes these exact main checks with Cargo output outside the
source; source hashing and ARM derivation/metadata inspection also run. Evidence
is copied into the work tree only after Nix operations finish:

```sh
export CARGO_TARGET_DIR="$TMPDIR/cargo-target"
nix --extra-experimental-features 'nix-command flakes' develop --no-write-lock-file path:. --command cargo clippy --locked --all-targets -- -D warnings
nix --extra-experimental-features 'nix-command flakes' develop --no-write-lock-file path:. --command cargo test --locked
nix --extra-experimental-features 'nix-command flakes' flake check --no-write-lock-file --no-build --all-systems path:.
nix --extra-experimental-features 'nix-command flakes' build --max-jobs 1 --no-write-lock-file --no-link --print-out-paths -L path:.#checks.x86_64-linux.format path:.#checks.x86_64-linux.evaluation path:.#checks.x86_64-linux.workflow path:.#checks.x86_64-linux.install-plan-contracts
nix --extra-experimental-features 'nix-command flakes' build --max-jobs 1 --no-write-lock-file --no-link --print-out-paths -L path:.#checks.x86_64-linux.installer-iso-boot
```

Native Clippy and 26 library/eight CLI tests pass. Both architectures pass
`flake check --no-build --all-systems`, including the new ARM check definition
and negative installed-target assertion. Local workflow tests pass (12 total,
one Linux-only check skipped on macOS). All four final light checks pass: formatting, evaluation assertions, 12 Linux
workflow tests and three contract tests over 38 fixtures.

The actual x86 ISO UEFI smoke regression passes with guest exit 0, metadata
equality, console/probe/help checks, NetworkManager/default route/gateway,
firewall, disabled SSH and clean poweroff. It uses QEMU 10.2.4, OVMF 202602,
two vCPUs and 3 GiB RAM, with no target disks attached; guest kernel is
6.18.60. Clock synchronization is not a smoke-test requirement and was false;
external DNS/HTTPS were not tested here. Secure Boot EFI state is unavailable,
so this is no evidence of enforcement compatibility.

ISO: `/nix/store/31fq689hni571x6zvwv9s0hgrg6a3zs8-kirios-installer-x86_64.iso/iso/kirios-installer-x86_64.iso`,
1,540,868,096 bytes, SHA-256
`6a5c1dc116841a97a1f617eddc1ebe7c553b3689c716b7b3259b719ddde63a1c`.
Smoke result: `/nix/store/vrn2awqw98rrb0y92sw9ihky41aq6zxb-kirios-installer-iso-rescue`.
Selected evidence preserves exact firmware/EFI/GRUB hashes and QEMU argv; raw
console/build logs remain in ignored remote artifacts. No binary media or full
logs are committed. This smoke run does not repeat installed-system acceptance.

Local post-report checks also pass: `git diff --check`, `cargo fmt -- --check`,
all 12 workflow tests (one Linux-only skip on macOS), JSON parsing, AST parsing
for ten Python files, `bash -n` for the changed boot harness guest scripts and
343 local Markdown links with no missing targets.

## Development failures

Job `11ec70d720674518a513709e02a64cb7` failed evaluation: the first new test
incorrectly required empty sudo rules/configuration, ignoring upstream rescue
root/wheel rules. It now checks absence of KiriOS-specific helper rules instead.
Inspection also caught overlapping template/installed storage in the negative
ARM target test; that test disables template storage so the expected architecture
assertion is exercised. Both corrections preserve product write restrictions.

Job `e96462f7de384069873def4d2a13f418` passed native tests, then was deliberately
cancelled (143) during evaluation before ISO work, after final help review found
that ARM runtime plan review must also be described as unsupported. The final
job retests the complete implementation snapshot. No cancelled/failed job is
used as ARM or ISO acceptance.

## Remaining gate

ARM native package/ISO build, actual UEFI console boot, installed target
implementation, consent/refusal/no-write tests, offline installation, detached
login/reboot, Limine current/previous/repair and interrupted-journal acceptance
are **not run**. Runner endpoint/ownership, native KVM capability and actual ARM
fixture/device/firmware behavior remain unresolved. Keep ARM writes disabled
until the [runbook's remaining steps](../../docs/implementation/arm-installer.md)
pass. M2 desktop work is independent of ARM readiness; no MVP is claimed.
