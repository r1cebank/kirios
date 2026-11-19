# Developer install in a Parallels ARM64 VM

Run: November 19, 2026, UTC. Status: **installed and booted to the desktop by
hand; a developer path, not a qualified target.** Runbook:
[parallels-arm.md](../../docs/implementation/parallels-arm.md).

## Built

ARM runner job `344df91fe9a44a47810e98adb5b17085`, snapshot
`7146f2e76908f7ad9f81a02d021d5b49919340aa733e45fad149f87981c186ba`, exit 0. The
pinned `nixfmt --check` passed on the new Nix files, then:

```sh
nix build --no-write-lock-file -L --max-jobs 2 --cores 4 \
  path:.#packages.aarch64-linux.parallels-dev-iso
```

ISO `kirios-parallels-dev-aarch64.iso`, 2,923,726,848 bytes, SHA-256
`4161c059f7ab2e2318fc39313d085c9a7587feca3e0826cf03202deeea0a1486`, the same
after copying to the Mac. The installed system is
`nixos-system-kirios-parallels-26.05.20261105.c56a87d`.

## Installed

Parallels Desktop 27.1.0 on the Apple silicon Mac. A new VM: Linux preset,
4 CPUs, 8 GiB, one new expanding 32 GiB SATA disk, shared networking, virtio
display, EFI. Keyboard input was sent with `prlctl send-key-event`.

1. The live image booted to the console
   ([confirmation](screenshots/2026-11-19/parallels-arm/01-installer-confirmation.png)).
   The firmware vendor read `Parallels International GmbH.`; the only writable
   disk was `sda`, `harddisk1 SSD`, 32 GiB, blank. `/dev/dri/card1` and
   `renderD128` were present.
2. `sudo kirios-parallels-install` showed the disk and accepted
   `ERASE /dev/sda`. It partitioned, formatted, installed offline and set the
   `kirios` password with `passwd`
   ([installed](screenshots/2026-11-19/parallels-arm/02-installed.png)). The
   test password is a random value kept in the ignored, mode-0600
   `artifacts/parallels-vm-password.txt` on the Mac.
3. With the ISO disconnected and the disk first in the boot order, Limine
   booted to the greeter
   ([greeter](screenshots/2026-11-19/parallels-arm/03-greeter.png)). Password
   login started Kiri Desktop with Welcome, and every local diagnostic read
   "Observed" ([desktop](screenshots/2026-11-19/parallels-arm/04-desktop-welcome.png)).
4. On TTY2, `kirictl profile status` reported the `personal` binding; `rg` and
   `jq` came from the user profile; `~/.config/git/config` and
   `~/.config/nvim/init.lua` were store links; `uname -m` was `aarch64` and `/`
   was `/dev/sda2[/@root]` on Btrfs
   ([status](screenshots/2026-11-19/parallels-arm/05-profile-status.png)).

## Limits

- Not the product installer. Its guard is a Parallels firmware vendor, one
  blank writable disk and a typed confirmation, not the fixed QEMU identity.
- No automated test, no Parallels Tools, no reboot or recovery-generation
  checks, and no audio or input check beyond the greeter and console. Display
  rendering is software on the virtio display.
- Evaluating the image prints the upstream `boot.zfs.forceImportRoot` default
  warning for the live system.
