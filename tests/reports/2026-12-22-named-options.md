# Settings name every choice

Studio's mixer drew only the current value of each setting, and Classic's
Appearance buttons cycled through values without showing the others. The user
could not tell how to switch to Quiet or Classic. Every choice is now a named
button or slot with the current one filled, in all three experiences. Studio's
accent lane says "Always teal in Studio", because it cannot be changed there.
On/Off replaces true/false.

Screenshots: [Studio](screenshots/2026-12-22/named-options/24-studio-options.png),
[Classic](screenshots/2026-12-22/named-options/25-classic-options.png),
[Quiet](screenshots/2026-12-22/named-options/02-quiet-options.png).

## Tested

On the x86 runner, from the working tree on top of `a971cec`: `format`,
`evaluation`, `desktop-experience-vm`, `desktop-preferences-vm`,
`desktop-shell-vm` and `desktop-welcome-vm` (job
`b083a24aaedc4193ab4f783a543b3291`). By pointer, the tests choose wallpaper,
reduced motion and experience in Studio, go from Studio to Classic and from
Classic to Quiet and to Studio, and choose every saved setting in Classic.

A first run (job `59790a4f3d204e0cb33f1dc2a22ab9ae`) failed because the new
`OptionRow` type was missing from `qmldir`, so the shell did not load.

## Parallels ARM64 VM

The user installed `bfd771a` with `nixos-rebuild switch` on 23 December
(system `fr2wp05b…`). The shell restarted at 00:57 UTC without errors and kept
the saved Studio experience, no units failed, and the running QML files match
the repository apart from the `kirictl` path substituted at build time.

The user then switched between Studio, Quiet and Classic by name in the VM and
reported that it works.

## Not tested

- The other named settings on screen in the ARM64 VM.
- Keyboard selection inside Studio's and Quiet's controls, which is not offered.
