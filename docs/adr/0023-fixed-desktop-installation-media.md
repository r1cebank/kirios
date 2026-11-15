# ADR 0023: Separate fixed desktop installation media

Date: 2026-11-14. Accepted: 2026-11-15 after actual VM tests on November 14.

## Decision

Keep the accepted M1 console targets intact. Add a separate x86 desktop ISO and
fixed current/recovery outputs, built from the same pinned core, storage,
Limine and desktop modules. The default ISO remains console installation media.
The desktop live environment remains a console installer; installed first boot
provides the graphical session.

Extend InstallPlan v2 with the exact `vm-desktop` / `x86_64-linux` /
`features.desktop = true` combination. Existing console plans retain false.
Unknown combinations, ARM desktop, developer and gaming remain rejected.
Read-only review can describe either supported profile; the internal executor
must match the plan to its compile-time media profile before credential input
or any disk write. The selected immutable installation script and source/plan
hashes remain bound to the typed consent; no caller-selected store path, command,
Nix expression or runtime environment flag can select another target.

Use the unchanged fixed virtual disk identity, size, format layout, password
policy, sudo allowlist, journal stages and per-boot attempt lock. Initial desktop
recovery is another known generation with the same pinned kernel/capabilities;
it is not a backup of mutable state or proof of cross-release rollback.

Disable Firefox telemetry with its upstream `DisableTelemetry` policy. The
pinned browser otherwise opens an independent privacy-notice URL on first use,
even with its vendor Welcome page suppressed. Its packaged
`TelemetryReportingPolicy.sys.mjs` skips that notice when data submission is
disabled; the policy handler also disables health-report and usage uploads.
Do not forge notice acceptance or bypass a notification while allowing uploads.
Keep the homepage a user-changeable blank default. The same pinned
`HomePage.sys.mjs` maps `about:blank` to the local
`chrome://browser/content/blanktab.html`; the test recognizes that specific blank
page while continuing to reject unexpected startup navigation.

Use an explicit read-only SCSI CD-ROM with optical `bootindex=1` in the x86
ISO test fixtures, matching the accepted ARM transport. Host crash records for
the pinned QEMU 10.2.4 show `ahci_pio_transfer` -> `ide_transfer_start_norecurse`
-> `ide_atapi_cmd_reply_end` before Linux login with legacy `-cdrom` on q35.
This changes the emulator's optical transport, not the ISO, installed storage
layout, product bootloader or host hypervisor settings. Exclude guest RAM from
emulator core dumps with the verified `dump-guest-core=off` machine property;
retain text diagnostics rather than exporting memory dumps. Full actual-ISO
tests still have to pass on this explicit fixture.

Disable only PipeWire's optional X11 bell adapter through
`services.pipewire.extraConfig.pipewire` and upstream
`context.properties.module.x11.bell = false`. The pinned default configuration
guards `libpipewire-module-x11-bell` with that property. Actual fresh-install
logout and compositor-failure cores identify its X11 I/O error handler calling
`loop_destroy_source` after Xwayland teardown. Keep PipeWire/WirePlumber, virtual
PCM playback and Xwayland enabled; verify the adapter is absent from the running
server and require clean session journals. This is a declarative system drop-in,
separate from user-owned appearance/Welcome preferences. A corrected ISO and
full recovery test are required; the crash assertion is retained.

## Required evidence

Both-architecture evaluation and unchanged console installed-system paths;
shared Rust/schema negative cases; actual desktop ISO offline installation with
profile mismatch/consent/password refusals and unchanged full disk hashes;
ISO-detached password greeter, Welcome, offline apps, preferences, audio/session
recovery, reboot and previous-generation boot. Record all scope limits and
upstream issues. These gates pass in the [fresh-ISO acceptance report](../../tests/reports/2026-11-14-m2-desktop-iso.md), including clean virtual audio after actual last-session teardown and compositor failure. Acceptance is limited to the fixed disposable x86 KVM/UEFI fixture; general installation, ARM graphics and Secure Boot remain unqualified.
