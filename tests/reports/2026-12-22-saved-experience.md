# The desktop remembers Classic, Quiet or Studio

Run: December 22, 2026. Status: **passed** in the instrumented x86_64 test VM.
Decision: [ADR 0027](../../docs/adr/0027-saved-experience.md).

## Change

- `experience` is an optional v1 preference. Absent means classic, so existing
  files stay valid and are not rewritten.
- The shell saves the choice when it changes and restores it at start, including
  on a lock restored after a crash. Changes made during a write now queue
  instead of being dropped.
- The classic panel waits for the saved choice, at most two seconds, so it does
  not flash at login for Quiet and Studio users.
- `desktop-shell-vm`: the logout step now delays the portal by 60 s instead of
  8 s. It failed once in an earlier run because the portal finished starting
  before logout. The product is unchanged.

## Tested

On the x86 runner, from the working tree on top of `b8898c7`: `format`,
`desktop-experience-vm`, `desktop-shell-vm`, `desktop-preferences-vm` (job
`c469f01b88f641b99d1cf49d54f7a838`) and `workflow`, `evaluation`,
`install-plan-contracts`, `desktop-welcome-vm` (job
`72f820640f17480aaf22554edebeba71`). `nix flake check --all-systems --no-build`
evaluated both architectures. `cargo test --locked preferences` passed on the Mac.

- Studio returned after a shell restart, and after SIGKILL while locked; the
  compositor stayed locked and the password still unlocked.
- Quiet returned after logout, a UEFI reboot and a password login.
- Four rapid choices ended on, and saved, the last one. Classic restored the
  original document. A `kirictl` change was followed live. An accent change left
  the experience alone.
- [Restored lock](screenshots/2026-12-22/saved-experience/18-lock-restored-after-crash.png),
  [Quiet after reboot](screenshots/2026-12-22/saved-experience/24-quiet-after-reboot.png),
  [evidence](evidence/2026-12-22-saved-experience.json).

## Parallels ARM64 VM

On 23 December the user rebooted the VM (its first reboot since 19 November)
and signed in with the password. Studio returned: the shell loaded at 01:17 UTC
with `experience: studio` from the user's saved file, and no unit failed.

## Not tested

- The absence of a classic flash at login was not observed directly; the test
  checks the settled desktop.
- An experience change when the file is invalid or cannot be written.
- Rolling back to a generation that predates the field. By design it uses
  defaults and preserves the file (see the ADR).
- Physical hardware.
