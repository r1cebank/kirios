{
  config,
  lib,
  pkgs,
  modulesPath,
  ...
}:
let
  cfg = config.kirios.installer;
  arch = pkgs.stdenv.hostPlatform.uname.processor;
  metadata = pkgs.writeText "kirios-installer-source.json" (
    builtins.toJSON (
      cfg.sourceMetadata
      // {
        system = pkgs.stdenv.hostPlatform.system;
        liveBootloader = "upstream-grub-efi";
        installedBootloader = "limine";
        secureBootSupported = false;
        installerStage = "M1-01-rescue-only";
      }
    )
  );
in
{
  imports = [ (modulesPath + "/installer/cd-dvd/installation-cd-minimal.nix") ];

  options.kirios.installer = {
    enable = lib.mkEnableOption "KiriOS development installation media";
    sourceMetadata = lib.mkOption {
      type = lib.types.attrs;
      description = "Public provenance supplied by the locked flake, without credentials or local paths.";
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = builtins.elem pkgs.stdenv.hostPlatform.system [
          "x86_64-linux"
          "aarch64-linux"
        ];
        message = "KiriOS: the development ISO supports x86_64-linux and aarch64-linux only.";
      }
    ];

    system.nixos.distroName = "KiriOS";
    system.stateVersion = "26.05";
    networking.hostName = "kirios-live";
    networking.firewall.enable = true;
    services.openssh.enable = lib.mkForce false;
    # Do not auto-assemble attached RAID members in the rescue environment.
    boot.swraid.enable = lib.mkForce false;
    boot.zfs.forceImportRoot = false;
    boot.zfs.forceImportAll = false;
    boot.loader.timeout = lib.mkForce 3;
    boot.kernelParams = [
      (if pkgs.stdenv.hostPlatform.isx86_64 then "console=ttyS0,115200n8" else "console=ttyAMA0,115200n8")
    ];
    isoImage = {
      makeEfiBootable = true;
      makeBiosBootable = false;
      volumeID = "KIRIOS_${arch}";
    };
    image.baseName = lib.mkForce "kirios-installer-${arch}";
    nix.settings.experimental-features = [
      "nix-command"
      "flakes"
    ];

    environment.systemPackages = with pkgs; [
      curl
      dnsutils
      jq
      openssl
      pciutils
      usbutils
    ];
    environment.etc = {
      "kirios/installer-source.json".source = metadata;
      "kirios/installer-help.txt".source = ./help.txt;
    };
    system.build.kiriosInstallerMetadata = metadata;
    services.getty.helpLine = lib.mkForce ''
      KiriOS development rescue image (M1-01).
      Local nixos/root accounts have empty passwords; nixos has passwordless sudo.
      SSH is disabled. Secure Boot must be disabled.
      Kiri Setup and guarded installation are not implemented yet.
      Read: cat /etc/kirios/installer-help.txt
    '';
  };
}
