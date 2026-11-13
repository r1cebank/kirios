# Current Installer UI and Screenshot Capture

Date: 2026-11-11. The development ISO interface remains the text-based **Kiri
Setup** menu, disk diagnostics and upstream NetworkManager `nmtui connect`. An
opt-in Hyprland/UWSM session now has
[actual desktop, lock and TTY screenshots](../../tests/reports/2026-11-09-m2-01-acceptance.md)
from its passing native x86 UEFI VM test. See the [desktop runbook](desktop.md).
[M2-02 captures](../../tests/reports/2026-11-09-m2-02-acceptance.md) add the password text greeter, offline Foot/Thunar/Firefox, compositor crash recovery and independent TTY/reboot login. [M2-03 captures](../../tests/reports/2026-11-09-m2-03-acceptance.md) add the real Kiri Shell background, panel, launcher and shell recovery. [M2-04 captures](../../tests/reports/2026-11-10-m2-04-acceptance.md) add actual appearance controls, safe fallback and the same user choices after activation and UEFI reboot. Graphical installer work remains pending. The instrumented
desktop test is separate from fresh-ISO desktop acceptance.

[Historical ISO screenshots and provenance](../../tests/reports/2026-11-08-installer-ui.md)
are captured from the accepted M1-04 ISO, with clean source identity and diskless
poweroff verified.

Kiri Setup starts automatically on the live ISO's tty1. Its menu offers network,
clock/source checks, connection configuration, disk observations and return to
the rescue shell. The explicit experimental VM formatter is a separate terminal
command; the default menu does not format disks. Secure Boot remains unsupported.

## Reproduce a real console capture

Use the [Mac/Linux workflow](development-workflow.md), a fresh snapshot/job and
the exact immutable ISO path from its acceptance report. From a Linux job:

```sh
python3 tests/vm/capture-ui.py --iso /nix/store/ACCEPTED-ISO-OUTPUT/iso/kirios-installer-x86_64.iso
```

`ACCEPTED-ISO-OUTPUT` is a placeholder; use a recorded, already-realized output.
The harness evaluates QEMU/OVMF paths from the locked Nixpkgs input. It boots the
unmodified ISO under KVM with disposable firmware variables, no target disks,
shared directories or SSH service. It switches the ordinary console to tty1,
captures the initial menu through QMP `screendump`, sends the real `2`/Enter keys,
checks that `nmtui` started, captures that connection screen and powers off.
Review both images visually; process presence alone does not prove screen content.
Shutdown uses the normal ACPI power button through QMP while draining serial
output, avoiding a race with the serial shell prompt.

Outputs are `artifacts/ui-capture/{01-kiri-setup,02-network-connections}.ppm`,
`evidence.json` and ignored raw logs. The pinned `qemu_test` lacks libpng, so it
exports native PPM screenshots. Retrieve files explicitly through `remote.py
fetch`; on the Mac convert them losslessly for display with:

```sh
sips -s format png INPUT.ppm --out OUTPUT.png
```

`INPUT.ppm` and `OUTPUT.png` are placeholders for the retrieved artifact paths.
Keep the original PPM hashes and record PNG hashes after conversion. Save only
visually reviewed images and small sanitized provenance in `tests/reports/`.
Never capture real Wi-Fi passwords or account credentials. The capture uses only
the VM's synthetic wired connection; it does not validate physical Wi-Fi.

[M2-05 original captures](../../tests/reports/2026-11-11-m2-05-acceptance.md) show actual offline Kiri Welcome, skipped/completed desktops, UEFI reboot persistence, damaged-state Escape and manual reopening. These are development styling, not approved final branding.
