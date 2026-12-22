# Classic lock password field

The classic lock looked stuck in the Parallels ARM64 VM: Hyprlock fades out an
empty password field by default, so only the "Session locked" label was shown
until the user typed. `fade_on_empty = false` keeps the field visible.

## Tested

On the x86 runner: `nix flake check --all-systems --no-build`, `evaluation` and
`format` (job `4710a584c64940f98383b4604024ddbd`); `desktop-experience-vm` and
`desktop-shell-vm` (job `da2710194aa74348a3f9e53462b876f9`). The experience test
now checks the field's pixels before typing, then unlocks with the password
([screenshot](screenshots/2026-12-22/classic-lock/18b-classic-lock.png)).

In the ARM64 VM, over SSH, the saved experience from `e3a54cc` returned after a
shell restart (Studio) and after SIGKILL (Quiet).

## Not tested

- This fix, and an experience returning after a reboot, in the ARM64 VM.
