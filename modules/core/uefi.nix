{ config, lib, ... }:
{
  options.kirios.uefi.enable = lib.mkEnableOption "KiriOS UEFI boot through upstream Limine";
  config = lib.mkIf config.kirios.uefi.enable {
    fileSystems."/boot".options = [ "umask=0077" ];
    boot.loader = {
      grub.enable = false;
      systemd-boot.enable = false;
      efi = {
        canTouchEfiVariables = lib.mkDefault false;
        efiSysMountPoint = "/boot";
      };
      limine = {
        enable = true;
        efiSupport = true;
        biosSupport = false;
        efiInstallAsRemovable = true;
        enableEditor = false;
        maxGenerations = 5;
        style.interface.branding = "KiriOS";
      };
      timeout = 3;
    };
  };
}
