# Desktop session development

M2-01 introduces an opt-in session. The accepted fixed-VM installer targets stay
console-only until the later M2 installation gate. `vm-desktop` and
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
is configured. The branded UWSM desktop entry is reserved for the M2-02 greeter.

Home Manager owns immutable Hyprland, lock and idle defaults. The explicit
Hyprlang format matches the locked Hyprland 0.55.4 parser; Home Manager 26.05's
default format is Lua. A future pin update must revalidate the format and all
settings against the actual compositor. These defaults do not create the mutable
Kiri Shell preference file planned in M2-04.

Portal selection uses Hyprland plus GTK, with GTK for file selection. Audio uses
PipeWire, its PulseAudio compatibility server and WirePlumber. Clipboard tools
do not enable persistent clipboard history. Screenshot selection places PNG
data in the clipboard. No external asset download is needed to start the session.

## Manual session and recovery

On a desktop-enabled system with a runtime account password and a compatible
DRM/EGL device, log in on a TTY and run:

```sh
uwsm start -F -- /run/current-system/sw/bin/Hyprland
```

| Binding | Action |
|---|---|
| Super + Enter | Foot terminal through `uwsm app` |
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
if graphics fail. Greeter, browser/file manager and shell UI belong to later M2
tickets.

## VM acceptance

Run through the [Mac/Linux workflow](development-workflow.md) on the native x86
runner, with outputs outside the source directory:

```sh
nix --extra-experimental-features 'nix-command flakes' flake check \
  --no-build --no-write-lock-file path:.
nix --extra-experimental-features 'nix-command flakes' build \
  --no-write-lock-file --no-link --print-out-paths -L \
  path:.#checks.x86_64-linux.desktop-vm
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
with desktop, Quickshell, mutable preferences and `kirictl doctor` remain the
later M2 MVP gate. Secure Boot remains unsupported.

## Locked sources

The implementation must be evaluated against `flake.lock`, rather than option
names from an unpinned wiki:

- [NixOS Hyprland module](https://github.com/NixOS/nixpkgs/blob/c56a87d8e41ce69bd2af57eb35dcc117a9dfca33/nixos/modules/programs/wayland/hyprland.nix)
- [NixOS UWSM module](https://github.com/NixOS/nixpkgs/blob/c56a87d8e41ce69bd2af57eb35dcc117a9dfca33/nixos/modules/programs/wayland/uwsm.nix)
- [Home Manager Hyprland module](https://github.com/nix-community/home-manager/blob/24f2190587513b9c2f73db112a17844ae912d965/modules/services/window-managers/hyprland.nix)
- [Home Manager Hypridle module](https://github.com/nix-community/home-manager/blob/24f2190587513b9c2f73db112a17844ae912d965/modules/services/hypridle.nix)
- [Home Manager Hyprlock module](https://github.com/nix-community/home-manager/blob/24f2190587513b9c2f73db112a17844ae912d965/modules/programs/hyprlock.nix)
