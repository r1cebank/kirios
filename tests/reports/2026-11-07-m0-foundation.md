# M0 Foundation Acceptance

Date: 2026-11-07 (Asia/Tokyo). Status: **passed** for the M0 evaluation and
x86_64 UEFI VM gate. M1 and later milestones are not started. This is a prebuilt
console VM test, not an ISO installation, desktop MVP or physical-host qualification.

## Implemented

- `flake.nix`/`flake.lock`: aligned NixOS/Home Manager 26.05, one Nixpkgs input,
  Disko pinned but unused until M1, both Linux architectures.
- `modules/core/`: opt-in core defaults, integrated Home Manager, NetworkManager,
  locked initial account, firewall, password-required sudo and upstream Limine UEFI.
- `modules/hardware/` and four named hosts: generic virtio hardware for VMs and
  explicit evaluation-only storage labels; no guessed physical disk/GPU identity.
- Assertion tests for ARM Steam/NVIDIA/experimental kernels, unverified x86
  Steam/NVIDIA and an unflagged nonbaseline kernel. Both-architecture evaluation,
  formatting/workflow checks and pinned Linux dev shells.
- `tests/vm/foundation.nix`: real Limine UEFI boot, console login, Home Manager,
  gateway connectivity, owner-only ESP permissions, reboot and network recovery.
- GitHub-hosted CI definitions with immutable actions, read-only permissions and
  VM execution restricted to explicit dispatch on `main`.
- [Foundation runbook](../../docs/implementation/foundation.md),
  [source/update policy](../../docs/implementation/sources-and-updates.md) and
  `scripts/dev/inspect-foundation.py` for reproducible small evidence collection.

## Source and runner

Mac edits remain authoritative. Tests run on hashed source snapshots below the
authorized Linux Documents checkout. Git anchor revision:
`7c151c4f91724a61d0ae584f9c6319ac31ebe63e`; M0 and the preceding workflow changes
are uncommitted working-tree changes, so that Git revision alone does not identify
the tested source. Snapshot manifests retain each file's SHA-256 and mode.

| Component | Observed value |
|---|---|
| Build/test runner | CachyOS x86_64, Proxmox guest, kernel `7.3.1-1-cachyos`, 8 vCPUs, approximately 16 GiB RAM |
| Build interface | Mac agent -> SSH without agent forwarding -> serialized detached Linux job |
| Nix | `2.35.4`, daemon available, user untrusted; no trust/cache/root changes |
| Guest kernel | Stock Nixpkgs Linux `6.18.60`; no CachyOS kernel in KiriOS |
| Test QEMU / firmware | Pinned QEMU `10.2.4`, OVMF `202602`; guest log identifies KVM |
| Bootloader | Upstream NixOS Limine module, Limine `12.5.2`, UEFI removable path, BIOS disabled |
| Lock SHA-256 | `9b0a26060b9d85b58a0665fc61b406027afaf740950ff44263b441a36310e9a6` |

Input revisions are Nixpkgs `c56a87d8e41ce69bd2af57eb35dcc117a9dfca33`,
Home Manager `24f2190587513b9c2f73db112a17844ae912d965` and Disko
`cedd626e11b635470fa6f9fdb8ad79b0075dd7f9`. Their hashes/follows are in the real
generated lockfile; source license checks and update policy are documented.

## Commands and results

Commands below ran in Linux job work directories, with
`nix --extra-experimental-features 'nix-command flakes'` as the Nix prefix.
The Mac dispatcher was `python3 scripts/dev/remote.py start -- COMMAND...`.
Actual job states/exit codes were inspected; an SSH exit alone was not accepted.

| Check | Exact Nix command after the prefix | Result |
|---|---|---|
| Generate initial lock | `flake lock path:.` | Exit 0; fetched/reviewed on Mac |
| Both-architecture outputs | `flake check --no-write-lock-file --no-build --all-systems path:.` | Exit 0, all four hosts, both dev shells and architecture-specific checks evaluate |
| Complete native gate | `flake check --no-write-lock-file -L path:.` | Exit 0, format, six workflow tests, evaluation and real VM boot/reboot |
| Final small checks + named system build | `build --no-write-lock-file --no-link -L path:.#checks.x86_64-linux.evaluation path:.#checks.x86_64-linux.format path:.#checks.x86_64-linux.workflow path:.#nixosConfigurations.vm-test.config.system.build.toplevel` | Exit 0 after the final formatter correction |
| Native dev shell | `develop --no-write-lock-file path:. --command nixfmt --version` | Exit 0; pinned shell builds and formatter runs |
| Reproducible evidence | `python3 scripts/dev/inspect-foundation.py` (Python command, no Nix prefix) | Exit 0; host derivations, assertions, ARM graph and boot/config hashes collected |

The native gate intentionally omits building `aarch64-linux`; its separate
`--all-systems --no-build` run covers evaluation only. The evaluation check forces
all four toplevel derivations. All six negative selections are rejected with their
specific intended KiriOS assertion and a failing toplevel evaluation. Safe ARM
defaults and locked-account/disabled-SSH assertions pass. Inspection of **3,397**
ARM derivation graph entries found no selected Steam runtime, NVIDIA driver,
CachyOS or Zen kernel derivations under the collector's documented name checks.
This is a bounded dependency check, not an audit of every transitive source.

The guest has a fresh 8 GiB virtual target, 2 GiB RAM and two virtual CPUs.
`useBootLoader = true`, `useEFIBoot = true` and `directBoot.enable = false`
ensure the test does not skip Limine by passing a kernel directly to QEMU.
Observed checks:

1. UEFI firmware directory and `EFI/BOOT/BOOTX64.EFI` exist; the generated
   `/boot/limine/limine.conf` contains KiriOS entries and `protocol: linux`.
2. Multi-user target, NetworkManager, integrated Home Manager and console getty
   activate; the unprivileged `kirios` test login exists and owns its home.
3. `/boot` has mode 0700; the earlier world-accessible boot-seed warnings disappear.
4. NetworkManager reports connected, IPv4 has a default route and two ICMP probes
   to the QEMU gateway `10.0.2.2` succeed. SSH remains inactive.
5. The same VM reboots through firmware/Limine, reaches multi-user again and
   repeats successful gateway connectivity. The full test script takes 70.01s.

This tests local virtual networking, not Internet DNS/TLS, Wi-Fi or offline
installation. Automatic user login and the root test console are test-only
instrumentation, absent from the normal host outputs.

## Evidence and artifacts

| Evidence | Job / source snapshot |
|---|---|
| Passing native boot/reboot gate | Job `9b9367b9aa5b4fa1ae12ffc4bcb3491d`; snapshot `eee58112dfb1a7524223b11d8c7a097a38bd1d88f8a986afa3c83957bbdac4d7` |
| Final both-architecture evaluation | Job `a2b0bf3cf1114f6bab4456d04db476cb`; snapshot `413791849712351d6e72ba6710500397415a6e8cdd84a0894077501ad969f7a4` |
| Evidence collection | Job `ec8366df5c2e44f8b2182a49aa00a346`; same `413791…` snapshot; semantic VM configuration unchanged |
| Final native small checks + named build | Job `0eb9a3dc0ac647c293a4d2b367ae8efb`; snapshot `5362d97bdfac6ded6282b2b60fc6990f0c5afedd6e6c5b8a5dde41d10f3299f5` |
| Native dev shell | Job `b92efd1ea4884cb49106f9acc1c64aa8`; same `5362d9…` snapshot |

- VM result: `/nix/store/67f2j3ac9r1j92mk5w05wdn0yb0x0vk4-vm-test-run-kirios-foundation`.
- Result NAR hash: `sha256-h/0f72GqWE0NYR6VmUkkoUfwOHY7pnNUIu8DqIA2aDQ=`.
- Evaluation result: `/nix/store/373g2yz803b6liqmxyksnj7s5f3jd7xd-kirios-evaluation.json`.
- Copied `limine.conf` SHA-256:
  `e2f3b322a5a465cdaa6cd19962fbfc9588134f2640b0cd18b2f8bfc5d17e7b4a`.
- Copied `network.txt` SHA-256:
  `27e5a07913b8576b3267b97e56b73a621e7d8276586af0adb9d6e644a75a4677`.

Full logs/status are retained privately under remote
`~/Documents/kirios/artifacts/remote/runs/<job-id>/` and fetched Mac
`artifacts/remote/runs/<job-id>/`. The evidence job's `files/m0-evidence.json`
contains all host derivation paths and small copied guest files. These paths are
ignored, not public links or permanent backups. Nix outputs can be garbage
collected; no new retention roots or automatic cleanup were installed. Keep the
sanitized report in Git and retain required large artifacts separately.

## Failures found and resolved

- Initial evaluation accessed an unset `nixpkgs.hostPlatform`; every host now sets
  that option explicitly. Final evaluation passes.
- Plain `nix fmt` discovered the enclosing Git anchor and rejected untracked
  snapshot source. The runbook uses the explicit `path:.#formatter` output.
- The first reboot attempt disconnected because the driver starts QEMU with
  reboot disabled by default. Verified the pinned API/upstream usage and set
  `machine.start(allow_reboot=True)`; actual reboot now passes.
- Boot logs revealed world-readable ESP seed permissions. The normal UEFI module
  now sets `umask=0077`. A failing 0700 test exposed upstream VM replacement of
  `fileSystems`; the harness now carries the actual host policy through supported
  `virtualisation.fileSystems`. The assertion and absence of warnings pass.
- A manual line-wrap differed from pinned nixfmt style; the final small check
  caught it and the exact formatter style was restored.

Final Mac hygiene checks also passed: Python source syntax, CI YAML parsing,
111 local Markdown link targets and `git diff --check`. The final upload reruns
the workflow's source/credential guards; private connection settings, Python
caches and collected artifacts remain ignored.

No safety gate was waived. The upstream test environment also emits nonblocking
D-Bus duplicate-service/timesync-user notices; its VM profile disables timesyncd.
Time synchronization on a deployed or installer system is not qualified here.

## Security, unknown hardware and next work

No physical disk, host firmware, privileged host setting or remote source anchor
was changed. Only disposable VM images and ordinary Nix store/build artifacts were
written. Source upload credential guards pass; exported Limine/network files have
no host-home paths. No password, hash, Wi-Fi secret, SSH key, private source or
personal profile was added to the flake/store inputs. Generic template labels are
not authorization to install anywhere. Secure Boot is not configured or tested.

XPS model/PCI IDs/storage/Wi-Fi and ThinkStation CPU/GPU generation/storage remain
unknown as listed in the hardware specification. ARM has no native runner or boot
evidence. Hosted CI definitions have not been published/executed in this task;
local passing commands do not claim a green GitHub run.

Next: **M1-01**, a stock-based x86_64 installer ISO and real UEFI ISO boot before
implementing writes. M1 must separately prove guarded installation, ISO-detached
boot and current/previous-generation recovery. M1a owns LUKS; M2 owns desktop MVP.
