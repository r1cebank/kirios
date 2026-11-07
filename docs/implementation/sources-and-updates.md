# Locked Sources and Update Policy

Initial lock reviewed on 2026-11-07. `flake.lock` is authoritative for revision,
content hash and follows relationships; do not hand-edit hashes.

| Input | Declared source | Locked revision | Source license |
|---|---|---|---|
| Nixpkgs/NixOS | `github:NixOS/nixpkgs/nixos-26.05` | `c56a87d8e41ce69bd2af57eb35dcc117a9dfca33` | MIT (`COPYING`); individual packages have their own licenses |
| Home Manager | `github:nix-community/home-manager/release-26.05` | `24f2190587513b9c2f73db112a17844ae912d965` | MIT (`LICENSE`) |
| Disko | `github:nix-community/disko/cedd626e11b635470fa6f9fdb8ad79b0075dd7f9` | `cedd626e11b635470fa6f9fdb8ad79b0075dd7f9` | MIT (`LICENSE`) |

These are public upstream repositories. Home Manager and Disko follow Nixpkgs;
their own upstream Nixpkgs pins are not additional system inputs. Disko's exact
revision is selected intentionally and remains unused until M1.

Pinned source inspections cover the NixOS Limine module and installer Python,
`nixos/tests/limine/uefi.nix`, `virtualisation/qemu-vm.nix`, QEMU guest profile,
Home Manager NixOS module and license files. Limine 12.5.2 is selected by this
Nixpkgs revision. Its upstream module explicitly supports x86 and aarch64 and
selects `BOOTX64.EFI`/`BOOTAA64.EFI`; evaluation does not prove an ARM boot.
Its Nixpkgs package declares multiple licenses across bundled components: Apache
2.0, 0BSD, BSD-2-Clause, BSD-2-Clause-Patent, BSD-3-Clause, the Axis BSD variant and
MIT. Preserve upstream licensing when later distributing binaries/assets.

Only the stock Nix binary cache/trust configuration is used. No additional cache,
trusted user, remote builder credential or private input is configured in M0.
The lock verifies fetched content; it is not a substitute for reviewing executable
Nix input changes. Source files and build logs must contain no account secrets.

## Deliberate updates

1. Review upstream release/support/security information and proposed revisions.
   The initial 26.05 baseline needs a reviewed upgrade before its recorded support
   window ends; do not silently change release branches or compatibility baselines.
2. Edit declared release/revision choices on the Mac only when intended. In a
   synced Linux job run `nix flake update --flake path:. INPUT_NAME` with flakes
   enabled. This is an update operation, never an implicit validation step.
3. Fetch the generated `flake.lock`, inspect the full revision/hash/follows diff
   on the Mac and record why the input changed. Re-read affected module options.
4. Run both-architecture evaluation, native checks and real UEFI boot. For later
   installer changes also rerun install/eject/reboot and generation recovery.
5. Update this record and evidence before review/commit. Keep the prior lock in
   Git for a reviewed rollback. Do not bump stateVersion merely for a release update.

CI action pins were resolved from upstream tags on 2026-11-07:
`actions/checkout` v5 at `fbc6f3992d24b796d5a048ff273f7fcc4a7b6c09`, and
`cachix/install-nix-action` v31 at `d9186cbdca7adedf113a159fa91f725a27866771`.
Review action-source changes as executable supply-chain updates. These actions
are CI infrastructure, not flake inputs or guest dependencies.
