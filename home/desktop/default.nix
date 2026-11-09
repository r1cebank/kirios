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
  options.kirios.desktop.enable = lib.mkEnableOption "Kiri Desktop user defaults";

  config = lib.mkIf cfg.enable {
    home.packages = with pkgs; [
      foot
      wl-clipboard
      grim
      slurp
    ];

    wayland.windowManager.hyprland = {
      enable = true;
      package = null;
      portalPackage = null;
      systemd.enable = false;
      # Explicit for the locked 0.55.4 compositor; HM 26.05 otherwise selects Lua.
      configType = "hyprlang";
      settings = {
        monitor = ",preferred,auto,1";
        input.kb_layout = "us";
        general = {
          gaps_in = 5;
          gaps_out = 12;
          border_size = 2;
          "col.active_border" = "rgba(89b4faff)";
          "col.inactive_border" = "rgba(45475aff)";
        };
        decoration = {
          rounding = 6;
          blur.enabled = false;
          shadow.enabled = false;
        };
        animations.enabled = false;
        misc = {
          disable_hyprland_logo = true;
          disable_splash_rendering = true;
          background_color = "0x1e1e2e";
        };
        bind = [
          "SUPER, Return, exec, uwsm app -- ${lib.getExe pkgs.foot}"
          "SUPER, E, exec, uwsm app -- /run/current-system/sw/bin/thunar"
          "SUPER, B, exec, uwsm app -- /run/current-system/sw/bin/firefox"
          "SUPER, Q, killactive,"
          "SUPER, F, fullscreen,"
          "SUPER, L, exec, loginctl lock-session"
          "SUPER SHIFT, E, exec, uwsm stop"
          ''SUPER SHIFT, S, exec, ${lib.getExe pkgs.grim} -g "$(${lib.getExe pkgs.slurp})" - | ${pkgs.wl-clipboard}/bin/wl-copy --type image/png''
        ];
      };
    };

    services.hypridle = {
      enable = true;
      systemdTarget = "graphical-session.target";
      settings = {
        general = {
          lock_cmd = "${pkgs.procps}/bin/pidof hyprlock || ${lib.getExe pkgs.hyprlock}";
          before_sleep_cmd = "loginctl lock-session";
          after_sleep_cmd = "hyprctl dispatch dpms on";
        };
        listener = [
          {
            timeout = 300;
            on-timeout = "loginctl lock-session";
          }
          {
            timeout = 600;
            on-timeout = "hyprctl dispatch dpms off";
            on-resume = "hyprctl dispatch dpms on";
          }
        ];
      };
    };
    programs.hyprlock = {
      enable = true;
      settings = {
        general = {
          hide_cursor = true;
          ignore_empty_input = true;
        };
        background = {
          monitor = "";
          color = "rgba(1e1e2eff)";
        };
        label = {
          monitor = "";
          text = "KiriOS · Session locked";
          color = "rgba(cdd6f4ff)";
          font_size = 24;
          position = "0, 80";
        };
        input-field = {
          monitor = "";
          size = "320, 60";
          position = "0, -20";
          placeholder_text = "Password";
          fail_text = "Authentication failed";
          inner_color = "rgba(313244ff)";
          font_color = "rgba(cdd6f4ff)";
          outer_color = "rgba(89b4faff)";
        };
      };
    };
  };
}
