# ADR 0014: Prebuilt fixed-VM installation and runtime credentials

Date: 2026-11-08. Status: accepted for the fixed disposable x86_64 VM.
[Native and actual-ISO acceptance](../../tests/reports/2026-11-08-m1-05-acceptance.md)
passed; the limits below remain in force.

## Decision

Continue the M1-04 boundary with a distinct `kirios-setup --install-vm-plan FILE`
operation. The internal no-argument `kirios-vm-install` helper shares the format
executor's live ISO, caller, exclusive lock, source, device, terminal consent and
one-attempt guards. The existing format-only command retains its meaning.
Neither a preview nor previous consent authorizes this operation.

Installation initially supports only the exact disposable 16 GiB QEMU disk and
`kirios`, hostname `kirios-vm`, `en_US.UTF-8`, UTC, no optional features. A broader
plan can still be syntactically valid for read-only review; installation rejects
it. No physical target or caller-provided Nix, shell, source, path, credential
argument or command is allowed.

Build the current and initial recovery systems through the locked upstream
NixOS/Home Manager modules while building the ISO. Their complete closures are
reachable from the fixed installation script and present on the live image.
Verify their store contents before the timed destructive review. The script
contains their exact store paths; its hash is part of the `INSTALL-VM` phrase,
along with the plan, fresh disk observation and Disko script hashes. Source and
device checks repeat after hidden password input and final confirmation.

Use a dedicated `vm-install` host and enabled `vmTarget` module instead of the
M0 evaluation-only storage placeholders. Its four Btrfs/ESP mounts use the exact
virtual disk's by-id partition paths, avoiding global filesystem-label selection.
No arbitrary generated hardware expression is evaluated as root. The verified
source tree copied to `/etc/nixos` contains the exact installed configuration;
observed filesystem UUIDs and both closures are recorded separately in public
`/var/lib/kirios/installation.json`. The target configuration is selected with
`#vm-install`; it deliberately does not depend on the machine hostname matching
a flake output. User-authored later changes require normal root authorization.

After the reviewed Disko format, mount only the four fixed target filesystems.
Use pinned upstream `nixos-install --system` without channel copying, fetching,
building arbitrary expressions or prompting for a root password. Install the
initial recovery closure as generation 1, then current as generation 2; verify
the profile links and actual Limine files. These generations initially differ
in identity/label, with the same kernel and capabilities. Booting both qualifies
this installer/generation mechanism, not an upgrade across kernel releases.

Read the local account password twice from `/dev/tty` with echo disabled, before
final destructive consent. Require 12–128 printable ASCII characters excluding
colon in this limited path. Keep credentials in process memory and an anonymous
pipe only. Pass `kirios:<password>` to pinned `chpasswd --root ... --crypt-method
SHA512` on protected stdin; discard its output. No password or password hash is
Nix input, source metadata, an argument, environment variable or installation
log. Disable core dumps and clear retained secret buffers on ordinary exit.
The normal root account stays locked, sudo requires the user's password, SSH
stays disabled and there is no installed autologin. `users.mutableUsers = true`
preserves the runtime password across activation and previous-generation boots.
This VM experiment is unencrypted; local disk readers can access mutable data.

## Pinned upstream evidence

Inspected Nixpkgs `c56a87d8e41ce69bd2af57eb35dcc117a9dfca33`:

- `pkgs/by-name/ni/nixos-install/nixos-install.sh`: `--system`, `--root`,
  `--no-root-passwd`, `--no-channel-copy`; profile registration, closure copy and
  bootloader activation through `nixos-enter`.
- `pkgs/by-name/ni/nixos-enter/nixos-enter.sh`: private mount namespace, target
  activation and chroot command boundary.
- `nixos/modules/config/update-users-groups.pl`: existing shadow credentials
  survive activation with mutable users and no declarative password.
- `nixos/modules/system/boot/loader/limine/{limine.nix,limine-install.py}`:
  removable UEFI file and generation menu production. No Secure Boot claim.

`nixos-install` requires traversable mountpoint ancestors. Keep credentials and
logs under root-only `/run/kirios-installer`, and use the fixed, newly created
`/mnt/kirios-target` mountpoint with ordinary root-owned filesystem permissions.
Do not weaken the private runtime directory to satisfy that upstream check.

## Acceptance and limits

Require the actual ISO, ordinary live-user sudo path, password mismatch and wrong
consent with unchanged full target hashes, offline installation, ISO-detached
login/sudo, network, offline reboot, both generation identities and a rescue
repair followed by another detached boot. Check the actual runtime password hash
is absent from the installed store; never export it. Keep the sentinel's complete
hash unchanged across all boots. The harness creates its random credential only
in memory after the ISO is built and redacts any accidental terminal echo before
persisting console logs.

The shared lock/attempt marker still lives in RAM and does not implement durable
resume. Disko reopens paths; physical hotplug and concurrent rescue-root actions
remain outside this VM boundary. Cleanup failures are failures. M1-06 owns the
redacted durable journal, interruption and validated post-format recovery path.
The manual root rescue drill is a test/runbook, not a general recovery API.
ARM installation, encryption, desktop and signed releases remain later gates.
