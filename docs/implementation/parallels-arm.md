# Developer install in a Parallels ARM64 VM

A way to try the KiriOS desktop on an Apple silicon Mac. It is a developer
path, not a qualified target: the product installer still accepts only the
fixed QEMU fixture disk, and ARM graphics remain unqualified.

## What it installs

`nixosConfigurations.parallels-arm` (`hosts/parallels-arm`): the KiriOS
desktop, the restricted personal profile bound to the committed `personal`
example stage for user `kirios`, Limine on UEFI, and a GPT disk with a 1 GiB
`KIRIOS_ESP` and a Btrfs `KIRIOS_ROOT` (`@root`, `@home`, `@nix`). File systems
are found by label. `/etc/nixos` holds the source the image was built from.

## Media

`packages.aarch64-linux.parallels-dev-iso` is the pinned minimal NixOS live
image plus the prebuilt `parallels-arm` system, so installation is offline.
Build it on the native ARM runner and copy the ISO to the Mac:

```sh
nix build path:.#packages.aarch64-linux.parallels-dev-iso
```

## Installing

1. Create a Parallels VM: Linux, 4 CPUs, 8 GiB, one new blank 32 GiB SATA disk,
   shared networking, the default virtio display. Attach the ISO and boot it.
2. On the live console run `sudo kirios-parallels-install`.
3. The script refuses unless the firmware vendor is Parallels, the VM has
   exactly one writable disk, and that disk has no partitions or signatures.
   It shows the disk and requires `ERASE /dev/sdX` typed exactly.
4. It partitions, formats, installs offline and then asks for the `kirios`
   password (`passwd` inside the new system; nothing enters the store).
5. Shut down, disconnect the ISO, boot from the disk and log in at the greeter.

Never attach a physical disk or a disk with data to this VM.

## Not covered

No Parallels Tools (shared folders, clipboard, dynamic resolution). No
automated test drives this path. The first run is in the
[Parallels install report](../../tests/reports/2026-11-19-parallels-arm-dev-install.md).
