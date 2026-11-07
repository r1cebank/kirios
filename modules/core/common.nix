{ config, lib, ... }:
let
  cfg = config.kirios.core;
in
{
  options.kirios.core = {
    enable = lib.mkEnableOption "KiriOS core defaults";
    userName = lib.mkOption {
      type = lib.types.strMatching "[a-z_][a-z0-9_-]*";
      default = "kirios";
      description = "Initial local account; locked until a password is set at runtime.";
    };
  };

  config = lib.mkIf cfg.enable {
    system.stateVersion = "26.05";
    system.nixos.distroName = "KiriOS";
    nix.settings.experimental-features = [
      "nix-command"
      "flakes"
    ];
    networking.networkmanager.enable = true;
    networking.firewall.enable = true;
    services.openssh.enable = lib.mkDefault false;
    security.sudo.wheelNeedsPassword = true;
    users.users.${cfg.userName} = {
      isNormalUser = true;
      description = "KiriOS user";
      extraGroups = [
        "wheel"
        "networkmanager"
      ];
      # No credential is evaluated into the store. New accounts stay locked.
    };
    home-manager = {
      useGlobalPkgs = true;
      useUserPackages = true;
      users.${cfg.userName}.home.stateVersion = "26.05";
    };
    environment.etc."kirios/foundation.json".text = builtins.toJSON {
      schemaVersion = 1;
      hostName = config.networking.hostName;
      system = config.nixpkgs.hostPlatform.system;
      phase = "M0";
    };
  };
}
