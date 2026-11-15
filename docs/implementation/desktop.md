# Desktop session development

M2-01/M2-02 provide an opt-in desktop session and password text greeter. The original M1 fixed-VM installer targets stay
console-only. Separate `vm-desktop-install` / `vm-desktop-recovery` targets now pass [fresh-ISO desktop acceptance](../../tests/reports/2026-11-14-m2-desktop-iso.md). `vm-desktop` and
`arm-vm-desktop` are evaluation templates with placeholder storage; do not deploy
them to a host disk. ARM desktop evaluation is not ARM graphics qualification.

## Ownership and upstream integration

`modules/desktop/default.nix` exposes `kirios.desktop.enable`, enables the pinned
NixOS Hyprland/UWSM modules, graphics, portals, PipeWire and the Hyprlock PAM
service, and imports `home/desktop/default.nix` for the core account.

UWSM owns `graphical-session.target`, environment propagation and compositor
shutdown. Home Manager's Hyprland systemd integration is disabled and an
assertion rejects enabling it alongside UWSM. Hypridle has one Home Manager user
service attached to `graphical-session.target`; no duplicate `exec-once` startup
is configured. The branded UWSM desktop entry is the only session-menu entry exposed by the M2-02 greeter.

Home Manager owns immutable Hyprland, lock and idle defaults. The explicit
Hyprlang format matches the locked Hyprland 0.55.4 parser; Home Manager 26.05's
default format is Lua. A future pin update must revalidate the format and all
settings against the actual compositor. These defaults do not create the mutable
Kiri Shell [user-owned preference store](preferences.md), accepted in M2-04.

Portal selection uses Hyprland plus GTK, with GTK for file selection. Audio uses
PipeWire, its PulseAudio compatibility server and WirePlumber. Clipboard tools
do not enable persistent clipboard history. Screenshot selection places PNG
data in the clipboard. No external asset download is needed to start the session.

## Greeter and basic applications

The opt-in desktop now enables NixOS greetd and packaged tuigreet on TTY1.
This is a text password greeter; it launches the graphical UWSM session after
PAM authentication. The upstream-generated Kiri Desktop entry is available in
its session menu. Blank-password and automatic initial login are disabled.
The account must first receive its password at runtime. Neither the module nor
the evaluation templates provision credentials.

Set `kirios.desktop.greeter.enable = false` to retain manual TTY startup for
diagnostics. Ctrl+Alt+F2 provides a separate password login whether or not the
greeter/compositor works. After investigating from that console, a wheel user
can restart the login manager with `sudo systemctl start greetd.service`; sudo
requires the account password. Logging out or a compositor crash returns to the
greeter and requires authentication again. The greeter does not automatically
relaunch a failed desktop. See [ADR 0018](../adr/0018-password-greeter-and-offline-apps.md).

Foot is the terminal, Firefox the browser and Thunar the file manager. Firefox
and Thunar use their upstream NixOS modules. Browser profiles, file-manager
preferences and documents stay writable under the user account. No Git account
or external asset download is needed to open these applications. The browser
package follows NixOS updates; keep the supported-release maintenance cadence.
The immutable `OverrideFirstRunPage = ""` policy suppresses vendor Welcome
navigation; it does not make the user profile read-only. The startup watchdog
advisory was audited for M2-03; the upstream log warning remains. An extra offline
error tab is still observed. See [Kiri Shell acceptance](../../tests/reports/2026-11-09-m2-03-acceptance.md)
for actual captures and the remaining browser/audio follow-ups before the
integrated MVP gate.

## Manual session and recovery

On a desktop-enabled system with a runtime account password and a compatible
DRM/EGL device, log in on a TTY and run:

```sh
uwsm start -F -- /run/current-system/sw/bin/Hyprland
```

| Binding | Action |
|---|---|
| Super + Space | Toggle Kiri Shell application launcher |
| Super + Enter | Foot terminal through `uwsm app` |
| Super + E | Thunar file manager through `uwsm app` |
| Super + B | Firefox browser through `uwsm app` |
| Super + Q | Close the active window |
| Super + F | Toggle fullscreen |
| Super + L | Lock through logind and Hypridle |
| Super + Shift + S | Select a screenshot region and copy PNG |
| Super + Shift + E | Stop the UWSM session |
| Ctrl + Alt + F2 | Independent TTY login |

Idle policy requests a lock after five minutes and display power-off after ten;
input restores display power. The before-sleep hook requests a lock and the
after-sleep hook restores display power. Suspend/resume safety needs separate
end-to-end qualification before a physical laptop claim. There is no compositor
autologin or automatic restart loop in the product module. Use a TTY for recovery
if graphics fail. [Kiri Shell](kiri-shell.md) now provides the M2-03 background,
panel and launcher; [M2-04 preferences](preferences.md) now add live appearance and tested persistence.

## VM acceptance

Run through the [Mac/Linux workflow](development-workflow.md) on the native x86
runner, with outputs outside the source directory:

```sh
nix --extra-experimental-features 'nix-command flakes' flake check \
  --no-build --no-write-lock-file path:.
nix --extra-experimental-features 'nix-command flakes' build \
  --no-write-lock-file --no-link --print-out-paths -L \
  path:.#checks.x86_64-linux.desktop-vm \
  path:.#checks.x86_64-linux.desktop-login-vm
```

The NixOS test driver boots a disposable UEFI/Limine VM with virtio VGA and a
virtual HDA device. Its privileged control channel is test instrumentation;
this is not the unmodified ISO installer harness. The console and lock screen
use a password generated only inside the running guest, typed without keyboard
logging, and never evaluated into the Nix store. The audio backend discards
samples, so a virtual sink does not prove audible physical playback.

The [M2-01 runtime acceptance](../../tests/reports/2026-11-09-m2-01-acceptance.md)
records a 1280×800 virtio GPU DRM session using Mesa llvmpipe on stock Linux
6.18.60. It qualifies this software-rendered x86 VM path; ARM and physical GPU
support remain separate gates. Sysfs exposes card1's parent as `virtio-pci`, so
the test discovers DRM nodes rather than assuming card0 or a child-driver name.

The test checks session ownership, compositor configuration, actual monitor and
application mapping, Xwayland, clipboard, screenshot output, session portal
activation, audio service/sink discovery, lock/PAM unlock, the actual unchanged
five-minute idle policy, DPMS requests, session stop/restart
and password-authenticated TTY recovery. Export only reviewed screenshots and
sanitized evidence, keeping raw logs in ignored artifacts. Fresh ISO installation
with the tested desktop/Kiri Shell, mutable preferences and `kirictl doctor` remains the
later M2 MVP gate. Secure Boot remains unsupported.

The separate `desktop-login-vm` check exercises the default text greeter, wrong
and correct PAM credentials, the three product app bindings, GUI folder creation
and local HTML rendering with guest networking disabled. It also covers logout,
real compositor failure, TTY2 recovery while greetd is stopped, password sudo
restart and a disk-backed UEFI reboot with persistent user files. [M2-02 native
acceptance](../../tests/reports/2026-11-09-m2-02-acceptance.md) passed with actual screenshots. The independent manual-session/idle check also passed on the same source; both architectures evaluate and the four M1 installed-system closures remain identical.

## Locked sources

The implementation must be evaluated against `flake.lock`, rather than option
names from an unpinned wiki:

- [NixOS Hyprland module](https://github.com/NixOS/nixpkgs/blob/c56a87d8e41ce69bd2af57eb35dcc117a9dfca33/nixos/modules/programs/wayland/hyprland.nix)
- [NixOS UWSM module](https://github.com/NixOS/nixpkgs/blob/c56a87d8e41ce69bd2af57eb35dcc117a9dfca33/nixos/modules/programs/wayland/uwsm.nix)
- [Home Manager Hyprland module](https://github.com/nix-community/home-manager/blob/24f2190587513b9c2f73db112a17844ae912d965/modules/services/window-managers/hyprland.nix)
- [Home Manager Hypridle module](https://github.com/nix-community/home-manager/blob/24f2190587513b9c2f73db112a17844ae912d965/modules/services/hypridle.nix)
- [Home Manager Hyprlock module](https://github.com/nix-community/home-manager/blob/24f2190587513b9c2f73db112a17844ae912d965/modules/programs/hyprlock.nix)

- [NixOS greetd module](https://github.com/NixOS/nixpkgs/blob/c56a87d8e41ce69bd2af57eb35dcc117a9dfca33/nixos/modules/services/display-managers/greetd.nix)
- [tuigreet 0.11.1 manual](https://github.com/tuigreet/tuigreet/blob/0.11.1/contrib/man/tuigreet-1.scd)
- [NixOS Firefox module](https://github.com/NixOS/nixpkgs/blob/c56a87d8e41ce69bd2af57eb35dcc117a9dfca33/nixos/modules/programs/firefox.nix)
- [NixOS Thunar module](https://github.com/NixOS/nixpkgs/blob/c56a87d8e41ce69bd2af57eb35dcc117a9dfca33/nixos/modules/programs/thunar.nix)

- [Pinned tuigreet sole-session selection](https://github.com/tuigreet/tuigreet/blob/0.11.1/crates/tuigreet/src/greeter.rs#L320-L335)
- [Mozilla first-run page policy](https://firefox-admin-docs.mozilla.org/reference/policies/overridefirstrunpage/)

## Welcome and local diagnostics

[M2-05 acceptance](../../tests/reports/2026-11-11-m2-05-acceptance.md) adds first-use Kiri Welcome within the existing shell, offline Skip/Finish and separate persistent XDG state. [The runbook](welcome.md) documents read-only status/doctor and recovery. The fresh-ISO installation path and physical/ARM graphics qualification remain separate gates.
