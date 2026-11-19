# Fresh-ISO desktop regression after Quiet and Studio

Run: November 19, 2026, UTC. Status: **passed for the fixed disposable x86_64
KVM/UEFI fixture**. This repeats the [M2 fresh-ISO acceptance](2026-11-14-m2-desktop-iso.md)
on the source that carries the Quiet and Studio desktop work recorded in the
[experience report](2026-11-16-desktop-experience.md). It is a regression run,
not a new milestone gate.

## Source and environment

- Git `33b6459` on `main`; remote snapshot
  `5446ad4a6737ce4dd419b9d94290135a37646fd6e6af69b50f1e321985a0ac26`; installed
  source NAR `sha256-GXXAy1HeZeSi+qAs7yh1Zr5AYhIEyXOcyHpmY60RWH0=`.
- Same x86 runner, guest shape and pinned inputs as the 2026-11-14 report:
  nixpkgs `c56a87d8`, Hyprland 0.55.4, Linux 6.18.60, QEMU 10.2.4, OVMF 202602.
- Desktop ISO SHA-256
  `c1fb76ac5ab9f115be9acdfa650ad32d980ff6bed426f0de4f4d81e193a3548a`.

## Commands

Job `02af85b0f78b4c56bb08c0b43bfcaccb`, 00:22:54–00:53:44 UTC, exit 0:

```sh
nix --extra-experimental-features 'nix-command flakes' flake check \
  --all-systems --no-build --no-write-lock-file path:.
nix --extra-experimental-features 'nix-command flakes' build \
  --no-write-lock-file --no-link --print-out-paths -L --max-jobs 1 --cores 4 \
  path:.#checks.x86_64-linux.format \
  path:.#checks.x86_64-linux.install-plan-contracts \
  path:.#checks.x86_64-linux.workflow \
  path:.#packages.x86_64-linux.desktop-iso
```

The harness then ran directly, as in the accepted run: the job realised the
input derivations of `checks.x86_64-linux.installer-desktop` and executed that
check's own build command (`tests/vm/install-desktop.py` with the pinned
Python/Pillow/lz4, `qemu_test`, OVMF and `mkfs.ext4` store paths) into a job
output directory. Harness time: 00:42:24–00:53:44 UTC.

## Results

[Raw evidence](evidence/2026-11-19-desktop-iso-harness.json) reports `passed: true`:

- Offline ISO boot; console-profile, mismatched-password and wrong-consent
  requests refused without writes; sentinel disk hash unchanged before and after.
- Offline installation completed with a durable journal; the installed system
  booted with the ISO detached and no network device.
- Greetd password login, offline Welcome with local diagnostics, Foot, Thunar
  and Firefox (local page only) all worked.
- Virtual audio played at first login, after logout, after a compositor kill,
  after a cold reboot and in the previous generation; no PipeWire crash.
- TTY recovery passed; preference and Welcome receipt hashes survived the
  reboot and the previous-generation boot.
- Password hash absent from installer logs and the installed store; no
  credential echo.

## Screenshots

Reviewed in `screenshots/2026-11-19/desktop-iso/`:

| File | SHA-256 |
|---|---|
| 01-password-greeter.png | `c43e93e63ae90ea373675b2823a69f919b8db4fff9d9f61127121ba9db9cf34f` |
| 02-offline-welcome.png | `032cfe6c8d470366a803a8fbd38c279fe26d206e4d275096c09529df554bc2c6` |
| 03-offline-applications.png | `53b7b4bf73863d5c4100810ff17f8dc81501e6cdce64dddd2b40eddec8e85e5a` |
| 04-recovered-desktop.png | `64d1be41ad9d7fd1d72f1905cd27d5d4631a4c28865a1eb1f5c413351d55c0b4` |
| 05-after-detached-reboot.png | `7e3cb4511162e1e9f5a7bc0fc9377fdd2accc6f44af689b075de355a21113cfd` |
| 06-previous-generation.png | `23af81c201c502cc93debdf0b744f388136ac8f540a0cd0c6bb756e89a89e66c` |

Compared with the 2026-11-14 captures: Foot now has padding and the themed
palette, and the classic shell is otherwise unchanged. The Firefox window
titles and the Hyprland update notice after the compositor restart are the
same as before; the notice stays a known polish item. The earlier Foot
`[colors]` deprecation item is resolved by the terminal palette change.

## Not covered

- This harness exercises the classic shell only. Quiet and Studio are covered
  by `checks.x86_64-linux.desktop-experience-vm`, not by an installed-from-ISO
  run.
- No ARM run, physical hardware, GPU or Secure Boot qualification. ARM
  evaluation is covered by the all-systems flake check above only.
