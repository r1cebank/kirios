{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.kirios.desktop;
  greeterSessions = pkgs.runCommand "kirios-greeter-sessions" { } ''
    mkdir -p "$out"
    ln -s ${config.services.displayManager.sessionData.desktops}/share/wayland-sessions/kirios-hyprland-uwsm.desktop "$out/"
  '';
in
{
  options.kirios.desktop = {
    enable = lib.mkEnableOption "the opt-in Kiri Desktop session";
    greeter.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Use a password greeter on TTY1; TTY2 remains available for recovery.";
    };
  };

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
      {
        assertion =
          let
            home = config.home-manager.users.${config.kirios.core.userName};
          in
          !home.kirios.desktop.shell.enable || !home.programs.quickshell.systemd.enable;
        message = "KiriOS: Kiri Shell requires its single session-bound service; disable the generic Quickshell service.";
      }
    ]
    ++ lib.optionals cfg.greeter.enable [
      {
        assertion = !(config.services.greetd.settings ? initial_session);
        message = "KiriOS: the desktop greeter requires password login, without an initial autologin session.";
      }
      {
        assertion = config.services.getty.autologinUser == null;
        message = "KiriOS: the desktop recovery console must require login.";
      }
    ];

    environment.etc."xdg/kirios/defaults.json".source = ../../desktop/theme/defaults.json;
    environment.etc."xdg/kirios/tokens.json".source = ../../desktop/theme/tokens.json;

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
      # The pinned optional X11 bell adapter crashes when Xwayland closes.
      # Its upstream condition keeps PCM/device/session management unchanged.
      extraConfig.pipewire."90-kirios-x11-bell"."context.properties"."module.x11.bell" = false;
    };
    security.pam.services.hyprlock = { };
    # Kiri Shell's lock for Quiet and Studio; same default policy (ADR 0024).
    security.pam.services.kirios-lock = { };
    fonts.packages = [ pkgs.dejavu_fonts ];
    programs.firefox.enable = true;
    # Kiri Welcome owns distribution onboarding. Suppress Firefox's first-run
    # navigation so the browser is immediately usable without network access.
    programs.firefox.policies.OverrideFirstRunPage = "";
    # The pinned browser's independent data-reporting notice otherwise opens
    # an unreachable privacy tab on first offline use. Disable its telemetry
    # through the upstream policy instead of pretending notice was accepted.
    programs.firefox.policies.DisableTelemetry = true;
    programs.firefox.policies.Preferences."browser.startup.homepage" = {
      Value = "about:blank";
      Status = "default";
    };
    programs.thunar.enable = true;

    services.greetd = lib.mkIf cfg.greeter.enable {
      enable = true;
      useTextGreeter = true;
      settings.default_session = {
        user = "greeter";
        command = lib.escapeShellArgs [
          (lib.getExe pkgs.tuigreet)
          "--time"
          "--greeting"
          "KiriOS | Sign in to Kiri Desktop | Ctrl+Alt+F2: recovery console"
          "--sessions"
          "${greeterSessions}"
          "--xsessions"
          "/var/empty"
        ];
      };
    };
    security.pam.services.greetd.allowNullPassword = lib.mkIf cfg.greeter.enable (lib.mkForce false);

    home-manager.users.${config.kirios.core.userName} = {
      imports = [ ../../home/desktop ];
      kirios.desktop.enable = true;
    };
  };
}
