# Actual Installer Console Screenshots

Date: 2026-11-08 (Asia/Tokyo). Status: **captured and visually verified** from
the [M1-04 accepted ISO](2026-11-08-m1-04-acceptance.md). This is a minimal text
installer UI. Hyprland/UWSM, the Quickshell panel and graphical desktop remain
M2 work; these images do not establish installation or desktop readiness.

## Images

Kiri Setup starts automatically on tty1 after the ordinary live-user login.
Its menu offers no-write preflight, NetworkManager connection configuration,
disk diagnostics and return to the rescue shell. The explicit VM formatting
command is separate; the default menu does not erase disks.

![Kiri Setup development menu](screenshots/2026-11-08/01-kiri-setup.png)

Selecting `2` opens upstream NetworkManager's connection screen. The test VM
has a synthetic wired connection and loopback; no physical Wi-Fi or credentials
are involved.

![NetworkManager connection screen](screenshots/2026-11-08/02-network-connections.png)

## Capture and provenance

Mac source/Git authority and the Documents-scoped CachyOS x86_64 Proxmox/KVM
runner remain unchanged. Job `448a0488d30f4edf9833655a336d7901`, capture-harness
snapshot `24af1b5f8896b0359b8479bb190d63140c1685ccbc9d053eff50d45284c08d42`,
passed with exit 0. It first requires the M1-04 evidence to have passed, then
hashes the original transferred source snapshot and requires equality with
the ISO metadata. Observed and embedded NAR both equal
`sha256-qbh9YGS9BeR0jkQnn7lar4SqWArR8E3hpf16JihEIiQ=` for snapshot
`aa20402dc5161ed0c553f5249d5855c6a6f1f76de804e9ea248d1cc0641d03f5`.
This confirms native Cargo output was excluded from the final embedded source.

The wrapper reads the accepted ISO path from the preceding job's evidence and
runs:

```sh
python3 tests/vm/capture-ui.py --iso /nix/store/jhx7d58sl74vwzf8whssw2k4020fwvnz-kirios-installer-x86_64.iso/iso/kirios-installer-x86_64.iso
```

ISO SHA-256 is
`e0f22732b0525cf72f0ba3808c27b4ab8dc32fa8b335b7bd33285ce99505411a`.
Pinned QEMU 10.2.4 and OVMF 202602 boot this unmodified image with fresh firmware
variables, **zero target disks**, no host block devices, shared directories or SSH
service. Serial console selects tty1, QMP captures the actual VGA framebuffer,
real `2`/Enter keys open the network screen and the harness checks `nmtui`.
The normal ACPI power button shuts down the guest; QEMU exits 0.

The pinned `qemu_test` omits libpng. Native PPM captures were retrieved with
`remote.py fetch` and converted on the Mac using `sips -s format png INPUT.ppm
--out OUTPUT.png`, substituting each retrieved file and the checked-in PNG path.
Both 1280×800 PNGs were visually inspected. No screen was reconstructed, cropped
or restyled. Original PPM and resulting PNG SHA-256 hashes are preserved in the
[selected evidence](evidence/2026-11-08-installer-ui.json).

Capture development exposed long Unix socket paths, unsupported QEMU PNG output
and a race sending shutdown input before the serial shell prompt returned.
Relative socket paths, native PPM output and ACPI shutdown with serial draining
resolved these harness issues. An earlier capture produced the same screens but
timed out during shutdown; the report uses the later successful job and accepted
ISO. Raw PPMs/logs remain ignored in the fetched jobs; only reviewed PNGs and
small sanitized provenance are committed. See the [capture runbook](../../docs/implementation/ui-capture.md).
