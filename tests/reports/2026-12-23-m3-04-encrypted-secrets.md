# M3-04: Optional encrypted secrets

Run: December 23, 2026. Status: **passed** in the x86_64 test VMs and in
evaluation for both architectures.
Decision: [ADR 0030](../../docs/adr/0030-encrypted-secrets-with-age.md)
(accepted). Runbook: [secrets.md](../../docs/implementation/secrets.md).

## Change

- A profile may list `secrets`, which must be age files. They are never staged.
- `kirictl secrets unlock` decrypts them into the user's memory-backed runtime
  directory for the current login. `lock`, `status`, `keygen` and `encrypt`
  complete the set.
- age private keys are now refused in ordinary profile files.
- `kirictl` carries age.

## Tested

On the x86 runner, from the working tree on top of `7793752`. All eleven checks
passed on one source snapshot (`0cb12c67e415…`), but over three jobs:

| Job | Passed |
|---|---|
| `cac6fb631bfb4a23ae02c370b53e5d45` | `nix flake check --all-systems --no-build`, `format`, `workflow`, `evaluation`, `install-plan-contracts`, `sync-vm`, `profile-vm`, `desktop-shell-vm`, `installer-preflight` |
| `aa21ea965886410fbb3ea0ab48b16e3e` | `desktop-preferences-vm`, `desktop-welcome-vm` |
| `49a9729366af4a8e863654128c343569` | `desktop-experience-vm` |

The first two jobs exited 1; see the failures below. Only documents changed
after that snapshot. Clippy is clean.

In `sync-vm`, with a random secret made inside the VM and kept in a private
repository on a second machine:

- It unlocked to a tmpfs file, mode 0400, equal to the original. Another local
  user could not read it. Without a login session it was refused.
- With no key, and with a different key, nothing was unlocked.
- The stage held neither the secret nor its encrypted form. The plaintext was
  not found in `/tmp`, `/home`, `/etc`, `/var` or the journal.
- A passphrase-protected key was created and used on a terminal. Without a
  terminal the command failed instead of waiting.
- Ending the user's session removed the unlocked secret and kept the key.

Rust tests also cover damaged files, all-or-nothing unlocking, outdated and
removed secrets, unsafe keys and directories, and plugin recipients.

## Failures found on the way

- Job `4eb3101b7cf24ed4a3c929b802fc1122`: the VM test committed an unchanged
  repository.
- Job `16b54bca83ed4c0cbb673c9c61926356`: the VM test's `expect` script never
  typed the passphrase, so the command stopped at its two-minute limit.

- Job `cac6fb63…`: the runner's disk filled up, so three desktop tests could not
  be built. Unreferenced Nix data was collected with the user's approval.
- Job `aa21ea96…`: `desktop-experience-vm` failed. After a switch from Studio to
  Quiet the pointer kept Studio's teal for over 20 seconds.

The first two were mistakes in the tests.

The last is **an open desktop problem**, not caused by this change, which touches
no desktop code. The same test passed alone on the same snapshot. Three VMs were
running when it failed. A likely cause, not confirmed: the shell hides the
pointer for 700 ms so that Hyprland's 500 ms check reloads it, and a busy machine
can miss that window.

## Not tested

- The ARM64 VM: evaluated only, not installed there.
- A graphical login and logout. The test started and ended the user's session
  with systemd lingering instead.
- Whether memory holding a secret was swapped to disk.
- The Nix store was not searched for the plaintext. `kirictl` gives a stage no
  secret, which the test checks, and has no other path to the store.
- Physical hardware.

## Limits

- A lost key cannot be recovered.
- Secrets must be unlocked after each login.
- Secret names are visible to anyone who can read the repository.
