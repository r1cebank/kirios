# Fresh-ISO desktop integration

Started: 2026-11-14. Reviewed: 2026-11-15. Status: accepted for the fixed x86 KVM/UEFI VM MVP; general installation remains disabled.

The [dated validation report](../../tests/reports/2026-11-14-m2-desktop-iso.md)
records passing actual ISO installation, detached desktop/audio/session recovery,
console safety regressions, original screenshots and the failures corrected before acceptance.

## Scope

Follow M2-05 with an independently selected x86_64 desktop installation image.
Preserve the four accepted console installed-system outputs and the default
console ISO interface. No physical disks, ARM graphics, encrypted installation
or Secure Boot qualification is included.

## Completed implementation sequence

1. Add fixed desktop current/recovery targets and a separate desktop ISO output.
   Prebuild both complete closures; retain the fixed 16 GiB disk, Btrfs layout,
   runtime credentials, journal, exact typed consent and one-attempt boundary.
2. Extend the v2 plan contract with one exact x86 desktop profile. Compile the
   permitted profile into each image's executor. Reject cross-image plans before
   password/erase consent. Keep developer/gaming and ARM desktop writes disabled.
3. Boot the actual desktop ISO without networking. Exercise profile mismatch,
   wrong consent and password mismatch with complete target/sentinel hashes.
   Install using the ordinary live-user sudo boundary, detach ISO and boot the
   installed Limine generation without host store sharing, SSH or a test agent.
4. Authenticate through the real greeter. Exercise Welcome/doctor, offline apps,
   preferences, audio graph/playback on a virtual sink, logout/login, compositor
   failure, TTY recovery, detached reboot and actual previous-generation boot.
   The Firefox privacy tab and PipeWire X11 bell teardown crash were reproduced,
   corrected through upstream settings and verified in rebuilt media.
5. Run both-architecture evaluation, pinned format/contracts/native Rust checks,
   relevant console installer regressions and source/closure comparisons. Keep
   source/build evidence and original screenshots; update status only after the
   corresponding actual VM gates pass.

## Ownership and evidence

Mac source/Git remains authoritative. Linux snapshots, jobs and disposable disks
stay beneath the runner user's Documents tree. Runtime credentials are generated
only after the image build, passed only through hidden prompts, and excluded from
public logs, arguments, configuration and Nix store inputs. Installed tests use
normal serial-console password/sudo authentication and real greeter input, with
QMP controlling only that disposable VM. No privileged product test service or
additional application-facing management API is introduced.

The [backlog](backlog.md), [VM installation runbook](vm-installation.md),
[Welcome acceptance](../../tests/reports/2026-11-11-m2-05-acceptance.md) and
[ADR 0023](../adr/0023-fixed-desktop-installation-media.md) define the boundaries.

## Linux validation entrypoints

Use the [Documents-scoped remote workflow](development-workflow.md). In its
Git-free source snapshot, select the desktop image explicitly:

```sh
nix --extra-experimental-features 'nix-command flakes' flake check \
  --all-systems --no-build --no-write-lock-file path:.
nix --extra-experimental-features 'nix-command flakes' build \
  --no-write-lock-file --no-link --print-out-paths \
  path:.#packages.x86_64-linux.desktop-iso
nix --extra-experimental-features 'nix-command flakes' build \
  --no-write-lock-file --no-link --keep-failed --print-out-paths -L \
  path:.#checks.x86_64-linux.installer-desktop
```

The image filename is `iso/kirios-desktop-installer-x86_64.iso` beneath the
package output. The VM check creates its own blank target and sentinel; its
`evidence.json` records completed observations and failure status. A built ISO
alone does not satisfy the VM check. The dated report distinguishes native
derivation results from a direct harness run with pinned tools, and records any
comparison used to test unchanged product files against an existing image.

The passing run used the same VM driver directly with pinned tools after Nix
exited; see the dated report for the distinction from earlier failed native VM
derivations. All five steps above are complete within the fixed-VM scope.

Use `valid-desktop.json` only after binding its release hashes to the actual
running image, as the harness does. For an eventual explicitly authorized
rebuild of this installed fixture, its configuration is
`/etc/nixos#vm-desktop-install`; the console target would remove desktop
capabilities. No rebuild or activation UI is implemented by this slice.
