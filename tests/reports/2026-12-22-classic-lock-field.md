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

## Lock entrance regression

`e3a54cc` reset the Quiet/Studio lock animation with a chained assignment. The
QML engine rejects it at run time ("not an lvalue"), so the lock appeared, and
unlocked, without its entrance. It was found in the ARM64 VM's journal; the
experience test did not look for that error. The values are now set one by one
and the test fails on any QML script error in the shell journal.

- With the stricter test and no fix it failed on that error, as intended (job
  `053f9cb704184b2e9752adba564ca745`).
- With the fix, the first run stopped earlier: Controls ignored Escape after
  rapid open/close clicks (job `e78144b6a2fe422eb8587ed8a84ee0fb`). An
  unchanged rerun passed (job `1aafeb8fe54042eab6ccde8453f7fac1`). The cause of
  that intermittent failure is not known; reopening while the panel is still
  closing may leave it without keyboard focus.

## ARM64 VM

`7dc244d` was built and installed in the Parallels VM. The active Hyprlock
configuration has `fade_on_empty=false`. The Quiet lock then engaged with no
script error in the shell journal, and the user reported that the checks passed.

## Not tested

- An experience returning after a reboot in the ARM64 VM: its journal shows no
  reboot since the install. The x86 test covers a UEFI reboot.
- The classic lock on screen in the ARM64 VM: its journal shows no Hyprlock run
  since the install.
