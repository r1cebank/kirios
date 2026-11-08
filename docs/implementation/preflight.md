# Kiri Setup Preflight

M1-02 adds a read-only Rust probe and a small terminal menu to the development
ISO. Installation, a target-selection wizard and Disko execution are not implemented.
The separate [M1-03 plan/review interface](install-plan.md) checks a supplied plan
and typed consent without granting write permission; its [native/ISO gate passed](../../tests/reports/2026-11-08-m1-03-acceptance.md).
Neither slice completes M1 or the desktop MVP.

Status: M1-02 passed the x86_64 no-write VM gate on the accepted
[supported upstream stable policy](maintenance-model.md).
See [acceptance evidence](../../tests/reports/2026-11-08-m1-02-acceptance.md) for
exact snapshots, the corrected source check, actual online/offline results and
unchanged full disk hashes. Physical Wi-Fi and installation remain unqualified.

## Frontends and contracts

Kiri Setup starts on the live `nixos` user's tty1. Choose checks, NetworkManager
connection setup, disk inspection, or `q` for the rescue shell. Other consoles
retain the rescue shell. Run these diagnostics there:

```sh
kirictl hardware probe --json
kirios-setup --check --json
kirios-setup
```

`kirictl` is the sole management CLI. `kirios-setup` is the installer frontend;
other planned management commands return an argument error until implemented.
Both frontends share `crates/kirios-preflight`, compiled by
`tools/package.nix` with fixed executable paths from pinned Nixpkgs. They do not
invoke a shell or escalate privileges. Each subprocess observation has a timeout;
raw subprocess stderr is discarded. UI strings remove terminal control characters.

JSON mode emits exactly one envelope on stdout, with no human diagnostics on
stderr. `schemaVersion`, `requestId`, `ok`, `warnings` and optional `data`/`error`
are described by [hardware-probe.schema.json](../../contracts/hardware-probe.schema.json)
and [preflight.schema.json](../../contracts/preflight.schema.json). The schema
identifiers are local URNs; tests resolve their references with an offline registry.
A failed preflight can retain diagnostic `data`; clients must inspect `ok` and the
exit status. Every hardware/preflight result has `installAllowed: false`.

| Exit | Meaning |
|---|---|
| 0 | Requested observation succeeded, or preflight checks passed; no write authorization |
| 2 | Unsupported command/arguments (`E_ARGUMENTS`) |
| 3 | Unsupported platform or missing UEFI (`E_UNSUPPORTED`) |
| 6 | Network, clock, DNS or HTTPS unavailable (`E_PREFLIGHT_BLOCKED`) |
| 8 | Invalid embedded source metadata (`E_SOURCE_INVALID`) or no review candidate (`E_NO_REVIEW_DISK`) |
| 9 | Incomplete device observations (`E_PROBE_UNAVAILABLE`) |

The implementation checks error conditions in the order source metadata,
platform/UEFI, disk availability, then connectivity/clock. A probe backend failure
prevents constructing a preflight report.

## Disk review policy

The probe combines `lsblk` JSON, mountinfo, swap observations, sysfs holders and
canonical `/dev/disk/by-id` links. Mounted or held nodes exclude their ancestors.
Incomplete graphs, duplicate identities, unknown container status, or failed
observations fail closed. Containers cannot offer disk review candidates.

Only whole, writable, non-removable disks of at least **16 GiB** with a nonempty
model, unique serial and by-id link can be preliminary candidates. This size is a
provisional review filter, not an installed-system capacity guarantee. Live media,
partitions, loop devices, mounted filesystems and swap remain excluded. Existing
filesystem information is shown; a missing filesystem label does not prove a
blank disk. Being eligible for review never establishes consent, data safety or
executor readiness. M1-03 binds a fresh observation to a reviewed immutable
plan; The separate [M1-04 VM formatter](vm-layout.md) repeats validation inside its privileged boundary.

## Network, secrets and source assurance

Connection setup launches pinned `nmtui connect` only with interactive stdin and
stdout. Enter Wi-Fi secrets exclusively inside NetworkManager. The Rust frontends
accept no Wi-Fi secret arguments, serialize no credentials and do not capture
`nmtui` output. Connection state belongs to NetworkManager in the ephemeral live
system, not Nix strings or generated source. No physical Wi-Fi radio is qualified
by the current VM tests.

Preflight checks NetworkManager connectivity, actual NTP synchronization,
resolution of the fixed source/cache hosts, and verified HTTPS to cache metadata
and the locked Nixpkgs revision. Curl disables user configuration, requires HTTPS,
keeps certificate verification and uses bounded connection/transfer times. No
user-supplied URL or arbitrary fetch command is accepted. An active time service
alone is insufficient; unknown synchronization blocks checks.

The ISO embeds `installer-source.json` and public `installer-flake.lock` under
`/etc/kirios`. Strict metadata parsing checks architecture/stage, input commit
formats, lock-content SHA-256 and matching lock revisions. The source NAR field
and the pinned Nixpkgs `flake.nix` SHA-256 are embedded at build time. The HTTPS
probe requires exact file bytes matching `nixpkgsFlakeSha256`, including leading
comments; it does not attempt to recognize Nix syntax from the first character.
The source NAR field is provenance: this slice does not fetch and authenticate a
complete target closure or verify a signed release manifest. An HTTPS response is an access
check, not proof of target content. M1-03 separately hashes the embedded development source
and lock during plan validation; its actual-ISO read-only acceptance passed.
The separate [VM formatter](vm-layout.md) implements a fixed experimental privilege boundary; OS installation remains unimplemented.

Secure Boot remains unsupported. The live ISO uses upstream GRUB EFI; installed
host templates use Limine. See [the ISO policy](installer-iso.md).

## Linux validation

Use the [Mac/Linux workflow](development-workflow.md), keeping all jobs under the
Documents clone. After syncing, run the following through `remote.py start --`:

```sh
export CARGO_TARGET_DIR="$TMPDIR/cargo-target"
nix --extra-experimental-features 'nix-command flakes' develop --no-write-lock-file path:. --command cargo test --locked
nix --extra-experimental-features 'nix-command flakes' develop --no-write-lock-file path:. --command cargo clippy --locked --all-targets -- -D warnings
nix --extra-experimental-features 'nix-command flakes' build --no-write-lock-file --no-link -L path:.#packages.x86_64-linux.kirictl path:.#checks.x86_64-linux.format path:.#checks.x86_64-linux.installer-preflight
nix --extra-experimental-features 'nix-command flakes' flake check --no-write-lock-file --no-build --all-systems path:.
```

The actual-ISO test attaches only disposable image files: a 16 GiB review disk
and a 128 MiB ext4 sentinel mounted read-only without journal replay. It invokes
both frontends as the ordinary `nixos` user, validates JSON schemas, exercises
piped-input credential refusal and offline failure, then powers off. Host-side
SHA-256 of both full raw images must match before/after. This demonstrates the
no-write path only, not installation, disk replacement handling or physical safety.
Positive network/clock/TLS conditions and failures are also covered with explicit
unit-test providers; distinguish these fixtures from actual network observations.

The sandbox permits the emulated gateway but may block external DNS/NTP/HTTPS.
For real online acceptance, use a fresh remote job with:

```sh
python3 scripts/dev/remote.py start -- python3 scripts/dev/online-preflight.py
```

This helper realizes the same locked sandbox-tested ISO, resolves tools from its
pinned input, then runs outside the build sandbox with `--require-online`.
It waits up to 90 seconds for real clock synchronization and requires preflight
exit zero before deliberately disconnecting networking. Results remain in the
job's `artifacts/online-preflight/` directory. A failed external service check is
a recorded limitation, never silently replaced by a fixture result.
