# M3-03: Settings per machine and a private profile layer

Run: December 23, 2026. Status: **passed** in the x86_64 test VMs and in
evaluation for both architectures.
Decision: [ADR 0029](../../docs/adr/0029-profile-hosts-and-private-layer.md)
(proposed). Runbooks: [profile.md](../../docs/implementation/profile.md),
[sync.md](../../docs/implementation/sync.md).

## Change

- A profile may list `hosts`. A machine's entry adds packages, and adds files or
  replaces common ones.
- `kirictl sync init URL --private` connects a second repository that is laid
  over the shared one. `pull` moves both or neither.
- A stage records its host and the private revision. The NixOS adapter refuses
  a stage made for another machine.
- `sync status`, `plan` and `pull` now report a list of `layers`. Stages written
  before this change must be written again.

## Tested

On the x86 runner, from the working tree on top of `05d2d51` (job
`d44c9ad867c34498bee59f005bf9f243`, 53 minutes, exit 0):
`nix flake check --all-systems --no-build`, then `format`, `workflow`,
`evaluation`, `install-plan-contracts`, `sync-vm`, `profile-vm`,
`desktop-preferences-vm`, `desktop-welcome-vm`, `desktop-shell-vm`,
`desktop-experience-vm` and `installer-preflight`. Clippy is clean.

- One shared profile staged for `kirios-vm` (x86_64) and `kirios-arm-vm`
  (ARM64): each configuration accepted its own stage, with the common part and
  its own additions, and refused the other's.
- In `sync-vm`, both repositories were fetched over SSH from a second machine.
  The preview named the source of each file and did not change the home. The
  stage matched a fixture computed independently of `kirictl`, another local
  user could not read it, and that fixture's configuration then activated.
- Reconnecting the shared repository over HTTPS kept the private one connected,
  and the last fetch stayed usable offline.
- Rust tests cover precedence, invalid and duplicate hosts, combined limits, a
  failed private fetch leaving the shared revision in place, and a damaged
  private connection stopping every command.

## Failures found on the way

Job `56d060917e344c70be07351582229fad` failed twice, both in the new tests: one
used a `git` command the VM lacks, and one expected a fixture's name to match
its folder.

## Not tested

- The ARM64 VM: evaluated only, not installed there.
- Two machines actually running one shared profile side by side. The ARM side
  was evaluated, not activated.
- Public hosting services, renaming a machine in use, and physical hardware.

## Limits

- Private describes the repository. Applied files are readable by every local
  user, and secrets do not belong in either repository (M3-04).
- A machine can add or replace, not remove.
- Applying is still an administrator's manual step until M4-03.
