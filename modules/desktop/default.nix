{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.kirios.desktop;
in
{
  options.kirios.desktop.enable = lib.mkEnableOption "the opt-in Kiri Desktop session";

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = config.kirios.core.enable;
        message = "KiriOS: the desktop requires the core profile and its integrated Home Manager account.";
      }
      {
        assertion =
          !config.home-manager.users.${config.kirios.core.userName}.wayland.windowManager.hyprland.systemd.enable;
        message = "KiriOS: UWSM must be the sole Hyprland session manager.";
      }
    ];

    programs.hyprland = {
      enable = true;
      withUWSM = true;
      xwayland.enable = true;
    };
    programs.uwsm.waylandCompositors.kirios-hyprland = {
      prettyName = "Kiri Desktop";
      comment = "KiriOS Hyprland session managed by UWSM";
      binPath = "/run/current-system/sw/bin/Hyprland";
    };
    hardware.graphics.enable = true;
    xdg.portal = {
      extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
      config.hyprland = {
        default = [
          "hyprland"
          "gtk"
        ];
        "org.freedesktop.impl.portal.FileChooser" = [ "gtk" ];
      };
    };

    security.rtkit.enable = true;
    services.pulseaudio.enable = false;
    services.pipewire = {
      enable = true;
      alsa.enable = true;
      pulse.enable = true;
      wireplumber.enable = true;
    };
    security.pam.services.hyprlock = { };
    fonts.packages = [ pkgs.dejavu_fonts ];

    home-manager.users.${config.kirios.core.userName} = {
      imports = [ ../../home/desktop ];
      kirios.desktop.enable = true;
    };
  };
}
