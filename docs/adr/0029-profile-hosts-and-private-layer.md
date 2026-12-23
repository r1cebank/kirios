# ADR 0029: Host additions and a private profile layer

Date: 2026-12-23. Status: accepted. Extends
[ADR 0026](0026-restricted-personal-profile.md) and
[ADR 0028](0028-git-profile-sync.md).

## Context

One person's machines share most settings but not all. People also publish
their dotfiles while keeping some of them, such as a work identity, out of the
public repository. A profile so far is one repository with the same content
everywhere.

## Decision

**Host additions.** A manifest may list up to 16 `hosts`, each with a `name`
and its own `packages` and `files`. On that machine the packages are added,
and a file replaces the common one with the same target. There is no way to
remove something: what does not belong everywhere belongs under the hosts that
want it.

**The host is the machine's own name**, `networking.hostName` in lower case.
It is not derived from the repository or guessed from hardware.
`kirictl profile check|stage --host NAME` previews or stages for another
machine; `sync` always uses this one. All hosts are validated on every machine.

**A stage says which machine it is for** when its profile lists any hosts, even
if this one is not among them. The NixOS adapter refuses to bind it on a
machine with another name. A profile without hosts gives a stage that any
machine accepts.

**A private layer is a second repository.** `kirictl sync init URL --private`
connects it next to the shared one, with its own address, branch, cache and
sign-in. It is an ordinary profile. The order is: shared, shared for this host,
private, private for this host; packages add up and a later file wins. The
shared profile names the result. The plan shows which repository each file
comes from.

- The shared repository must be connected first. If it is missing, or either
  connection is damaged, commands fail instead of leaving a layer out.
- `pull` fetches both. If one fails, neither saved revision moves.
- The limits of ADR 0026 apply to each part and again to the combined result.

**Private means the repository, not the applied files.** Applied files are in
the world-readable Nix store, like any profile file, and the binding record in
`/etc` lists the packages, targets and both revisions, without addresses. A
stage with a private layer is readable only by its owner until it is bound.
Secrets are refused where recognized and stay out of profiles until M3-04.

**Contract changes.** The stage and the binding record gain `privateRevision`
and `host`. Problems gain `layer` and `host`. Sync `status`, `plan` and `pull`
report a list of `layers`. The content hash covers the combined content only,
so equal content has an equal hash on any machine. Stages written before this
change must be written again; sync connections stay valid.

## Alternatives

- *Private files marked inside one repository.* The repository would have to
  stay private, which defeats publishing it.
- *Any number of layers.* Two cover the need and keep the order obvious.
- *Host by hardware or a saved choice.* Either can silently differ from the
  machine the administrator configures.

## Consequences

- Renaming a machine selects different additions and needs a new stage.
- Host names in a shared repository are public. They can be kept in the
  private one instead.
- KiriOS cannot tell whether a repository really is private.

## Validation gate

Rust tests for merging, precedence, hostile host entries, combined limits and
all-or-nothing pulls. Committed stages for two hosts and for both layers,
computed independently by the contract tests. Evaluation on both architectures:
each machine accepts its own stage and refuses the other's. A native x86 VM
test with both repositories on a second machine, through activation.
