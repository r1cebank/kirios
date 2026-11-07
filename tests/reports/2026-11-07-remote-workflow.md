# Mac/Linux Workflow Verification: 2026-11-07

Status: workflow established and tested. KiriOS M0 remains paused at the user's request to establish this workflow first. No distribution flake, lockfile, module or installer code was created.

## Environment and Source

- Mac: Darwin arm64, Python 3, Git and SSH; authoritative working tree with uncommitted workflow changes.
- Linux: CachyOS x86_64 guest under Proxmox, exposed Intel Core 3 N350, 8 vCPUs, approximately 16 GiB RAM and 307 GiB free; Python, Nix 2.35.4 and QEMU 11.1.3.
- Remote workspace anchor: `$HOME/Documents/kirios`; it remains clean on `main` tracking `origin/main`, revision `7c151c4f91724a61d0ae584f9c6319ac31ebe63e`.
- Source snapshots carry their own hash and Mac revision; the anchor revision alone does not identify the uncommitted source tested.
- Connection configuration stays ignored on the Mac; SSH host/key details are excluded from this report. Remote driver/snapshots/jobs live in the anchor's ignored `artifacts/remote/` directory.

## Implemented Files

[The workflow helper](../../scripts/dev/remote.py) provides configure, doctor, sync, start, status, logs, cancel and fetch. [Regression tests](../workflow/test_remote.py) cover archive safety, content integrity, dirty/untracked source selection, private-state/secret rejection, concurrent atomic writes and interrupted workers. [The operating guide](../../docs/implementation/development-workflow.md) and [ADR 0009](../../docs/adr/0009-mac-agent-linux-execution-workflow.md) define ownership and recovery.

## Observed Checks

All commands below ran from the Mac root using the configured helper unless stated otherwise. Doctor and client commands returned exit 0 except the intentional stale-source rejection. Remote job status is checked separately from client exit status.

| Check / exact command | Result |
|---|---|
| `python3 scripts/dev/remote.py doctor` | PASS: Nix daemon reachable; OVMF code/vars files present; QMP confirms KVM enabled in an actual diskless process |
| `python3 scripts/dev/remote.py sync` | PASS: files uploaded, manifest/content/mode verification on Linux; private config, `.git`, ignored artifacts and caches excluded |
| `python3 scripts/dev/remote.py start -- true` after local edits without sync | Expected client exit 1: source changed since sync; no job started |
| `python3 -m unittest discover -s tests/workflow -v` on Mac | PASS: six tests, one Linux-only recovery check skipped |
| Same unittest command as a remote workflow job | PASS: final six tests on Linux, no skips, exit 0 |
| `python3 scripts/dev/remote.py fetch d7460f4b077e454da580bd9fc5c8ecc3 workflow-output.json` | PASS: fetched logs/status/generated JSON into local ignored artifacts; generated JSON reports Linux/x86_64 and passed source verification |
| `python3 scripts/dev/remote.py cancel 4ae3ccc58b1d4ef09c8b1fdd67773b19` | PASS: selected sleeping job cancelled, state/exit 143 recorded; command process no longer exists; queued work starts afterward |
| `python3 scripts/dev/remote.py logs aad6b79109244fc8836cc247680bc36b` | PASS: literal `$(touch shell-injection-test)` printed; no marker file created; intended exit 7 retained |
| Direct SSH `git status --short --branch` in anchor | PASS: clean `main...origin/main`; no tracked file or index edits from workflow |

Job start returned in approximately one second while the first test slept five seconds. A later SSH status/fetch showed it completed after the initiating connection closed. This proves normal SSH closure handling on this host, not survival of host reboot or every possible session policy.

### Jobs and Snapshot Identity

| Job ID | Snapshot ID | Observed outcome |
|---|---|---|
| `d7460f4b077e454da580bd9fc5c8ecc3` | `4aa436c189fd83f1ea02f82b374e26c65389614463a551403d5e31781ba4aff6` | PASS, exit 0: verify every source hash, exclude Git/private config, sleep, generate JSON artifact |
| `4ae3ccc58b1d4ef09c8b1fdd67773b19` | `1a8fafa03d8d055de014dce6c63e2fe0ad4ac6ef31da4dc48d660cbf4f931e86` | Cancelled with exit 143 after observing it running |
| `aad6b79109244fc8836cc247680bc36b` | Same `1a8f...` snapshot | Observed queued, then failed with intended exit 7 after cancellation released the lock |
| `8e9af2a8bb84488a8bece4068e4d7253` | `10b06cb7152eda6b110a121fc47540d7d181d8b36702316ded0ecaaa6eee4a39` | PASS, exit 0: initial five regression tests on Linux |
| `daa75d4567214389b55d4c6dcdbb43c5` | Same `10b06...` snapshot | PASS, exit 0: native Nix derivation build |
| `c01807f5b5b3400f93eb863f9fe6abb9` | `c5a7055ab4633327accbd59d19a57ecb852ff7e011f203bc1e40d648fd13fd71` | PASS, exit 0: final six-test Linux suite, no skips; results fetched and inspected on Mac |

The tests directly exercise source traversal/symlink/duplicate-member rejection, environment/credential rejection, ignored-file exclusion, changed-file detection, overlapping atomic status writes and a missing worker's transition to `interrupted`. The interruption test simulates a missing worker; no Linux host reboot was performed for testing.

### Tiny Native Nix Build

The command below ran in a detached remote job. Its source revision was obtained from the specified NixOS release branch during read-only input research; this does not adopt a KiriOS lockfile or change the approved baseline.

```sh
python3 - <<'PY'
import subprocess
expression = """let pkgs = (builtins.getFlake "github:NixOS/nixpkgs/c56a87d8e41ce69bd2af57eb35dcc117a9dfca33").legacyPackages.x86_64-linux; in pkgs.runCommand "kirios-workflow-smoke" {} ''echo linux-x86_64 > "$out"''"""
subprocess.run(['python3','scripts/dev/remote.py','start','--','nix','--extra-experimental-features','nix-command flakes','build','--impure','--no-link','--print-out-paths','--expr',expression],check=True)
PY
```

It fetched approximately 20.7 MiB from the standard cache and built `/nix/store/vq4k8gcxwl839zsz6k7ans35vvixygjq-kirios-workflow-smoke.drv`. Output: `/nix/store/vgnf3jkbljqki1c9pvjli1ws8dh7mgrg-kirios-workflow-smoke`. A separate read verified the output content is `linux-x86_64`.

Logs/status from the artifact smoke, initial Linux suite and native Nix build were fetched into local `artifacts/remote/runs/<job-id>/`; large/private logs are not committed. Job metadata includes exact argv, source snapshot and timestamps.

## Security, Limits and Next Action

No root commands, disk operations, new service/trust policy or agent forwarding were introduced by this workflow. Source and retrieved archives reject links and traversal. Credential checks are limited heuristics; source/arguments/logs still need review. Workload commands are explicitly authorized developer argv under the SSH user; this is not the future privileged product API.

Snapshots/jobs are retained, with no automatic deletion or garbage collection. Cancellation targets a selected process group; workloads that deliberately daemonize descendants need separate inspection. All product gates remain unrun: NixOS host evaluation, Limine boot, ISO install/reboot, desktop, ARM builds and physical-hardware qualification.

Next: review the operating workflow and resume M0 only when requested.
