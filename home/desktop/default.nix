{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.kirios.desktop;
  tokens = builtins.fromJSON (builtins.readFile ../../desktop/theme/tokens.json);
  rgb = color: lib.removePrefix "#" color;
  # Foot has two live-switchable palettes. Dark is Studio's and also serves
  # classic; light is Quiet's. Kiri Shell signals terminals when the experience changes.
  footPalette =
    terminal:
    {
      background = rgb terminal.background;
      foreground = rgb terminal.foreground;
      selection-background = rgb terminal.selectionBackground;
      selection-foreground = rgb terminal.selectionForeground;
      cursor = "${rgb terminal.cursorText} ${rgb terminal.cursor}";
    }
    // lib.listToAttrs (
      lib.imap0 (index: color: lib.nameValuePair "regular${toString index}" (rgb color)) terminal.regular
      ++ lib.imap0 (index: color: lib.nameValuePair "bright${toString index}" (rgb color)) terminal.bright
    );
  tools = import ../../tools/package.nix {
    inherit pkgs;
    src = ../..;
  };
  shell = import ../../desktop/quickshell/package.nix {
    inherit pkgs;
    welcomeEnable = cfg.welcome.enable;
  };
  stopSession = pkgs.writeShellApplication {
    name = "kirios-session-stop";
    runtimeInputs = [
      pkgs.uwsm
      pkgs.systemd
      pkgs.coreutils
    ];
    text = builtins.readFile ../../desktop/session/stop.sh;
  };
  cursors = import ../../desktop/cursors/package.nix { inherit pkgs; };
  lockSession = pkgs.writeShellApplication {
    name = "kirios-session-lock";
    runtimeInputs = [
      pkgs.procps
      pkgs.coreutils
      pkgs.quickshell
      pkgs.hyprlock
    ];
    text = builtins.readFile ../../desktop/session/lock.sh;
  };
in
{
  options.kirios.desktop.enable = lib.mkEnableOption "Kiri Desktop user defaults";
  options.kirios.desktop.welcome.enable = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description = "Offer Kiri Welcome on first use within Kiri Shell; allow offline dismissal and manual reopening.";
  };
  options.kirios.desktop.shell.enable = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description = "Start Kiri Shell with the graphical session.";
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = !cfg.shell.enable || !config.programs.quickshell.systemd.enable;
        message = "KiriOS: Kiri Shell requires its single session-bound service; disable the generic Quickshell service.";
      }
    ];
    home.packages =
      (with pkgs; [
        foot
        wl-clipboard
        grim
        slurp
      ])
      # Pointer themes: the KiriOS ones and the complete base theme that classic
      # uses. No session-wide default theme is set on purpose. With one set,
      # Kiri Shell's toolkit draws its own pointer from it and ignores the
      # compositor's theme; without one it defers to the compositor, which the
      # shell switches per experience.
      ++ [
        tools
        cursors
        pkgs.bibata-cursors
      ];

    programs.quickshell = lib.mkIf cfg.shell.enable {
      enable = true;
      configs.kirios = "${shell}/share/kirios-shell";
      activeConfig = "kirios";
      # The upstream service lacks stop propagation and has a generic name.
      # Keep one namespaced service with an explicit UWSM lifetime below.
      systemd.enable = false;
    };
    systemd.user.services.kirios-shell = lib.mkIf cfg.shell.enable {
      Unit = {
        Description = "Kiri Shell panel and launcher";
        After = [ "graphical-session.target" ];
        Requisite = [ "graphical-session.target" ];
        PartOf = [ "graphical-session.target" ];
        StartLimitIntervalSec = 30;
        StartLimitBurst = 3;
      };
      Service = {
        ExecStartPre = "-${tools}/bin/kirictl preferences init --json";
        ExecStart = "${lib.getExe pkgs.quickshell} --config kirios --no-duplicate";
        Restart = "on-failure";
        RestartSec = 2;
        Environment = [ "QT_QUICK_CONTROLS_STYLE=Basic" ];
      };
      Install.WantedBy = [ "graphical-session.target" ];
    };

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
          "col.active_border" = "rgba(${rgb tokens.accents.blue}ff)";
          "col.inactive_border" = "rgba(${rgb tokens.border}ff)";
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
          background_color = "0x${rgb tokens.background}";
          # The locked watchdog restarts crashed compositors in safe mode.
          # UWSM instead ends the session and returns to password login.
          # Suppress only this advisory; the upstream warning remains in logs.
          disable_watchdog_warning = true;
          # A restarted Kiri Shell takes a held session lock back (ADR 0024).
          allow_session_lock_restore = cfg.shell.enable;
        };
        bind =
          lib.optional cfg.shell.enable "SUPER, Space, exec, ${lib.getExe pkgs.quickshell} --config kirios ipc call launcher toggle"
          ++ [
            "SUPER, Return, exec, uwsm app -- ${lib.getExe pkgs.foot}"
            "SUPER, E, exec, uwsm app -- /run/current-system/sw/bin/thunar"
            "SUPER, B, exec, uwsm app -- /run/current-system/sw/bin/firefox"
            "SUPER, Q, killactive,"
            "SUPER, F, fullscreen,"
            "SUPER, L, exec, loginctl lock-session"
            "SUPER SHIFT, E, exec, ${lib.getExe stopSession}"
            ''SUPER SHIFT, S, exec, ${lib.getExe pkgs.grim} -g "$(${lib.getExe pkgs.slurp})" - | ${pkgs.wl-clipboard}/bin/wl-copy --type image/png''
          ];
      };
    };

    programs.foot = {
      enable = true;
      settings = {
        # Text does not touch the window border in any experience.
        main.pad = "14x12";
        colors-dark = footPalette tokens.experiences.studio.terminal;
        colors-light = footPalette tokens.experiences.quiet.terminal;
      };
    };

    services.hypridle = {
      enable = true;
      systemdTarget = "graphical-session.target";
      settings = {
        general = {
          lock_cmd =
            if cfg.shell.enable then
              lib.getExe lockSession
            else
              "${pkgs.procps}/bin/pidof hyprlock || ${lib.getExe pkgs.hyprlock}";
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
          color = "rgba(${rgb tokens.background}ff)";
        };
        label = {
          monitor = "";
          text = "KiriOS · Session locked";
          color = "rgba(${rgb tokens.text}ff)";
          font_size = 24;
          position = "0, 80";
        };
        input-field = {
          monitor = "";
          size = "320, 60";
          position = "0, -20";
          # Hyprlock hides an empty field by default, leaving no visible prompt.
          fade_on_empty = false;
          placeholder_text = "Password";
          fail_text = "Authentication failed";
          inner_color = "rgba(${rgb tokens.highlight}ff)";
          font_color = "rgba(${rgb tokens.text}ff)";
          outer_color = "rgba(${rgb tokens.accents.blue}ff)";
        };
      };
    };
  };
}
