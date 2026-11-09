{ config, lib, ... }:
let
  cfg = config.kirios.vmTarget;
  disk = "/dev/disk/by-id/scsi-0QEMU_QEMU_HARDDISK_KIRIOS_TARGET_01";
in
{
  options.kirios.vmTarget = {
    enable = lib.mkEnableOption "fixed disposable-VM installed system";
    recovery = lib.mkEnableOption "initial recovery generation";
  };
  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = builtins.elem config.nixpkgs.hostPlatform.system [
          "x86_64-linux"
          "aarch64-linux"
        ];
        message = "KiriOS: VM installation supports only the fixed x86_64-linux and aarch64-linux fixtures.";
      }
    ];
    networking.hostName = "kirios-vm";
    kirios.core.userName = "kirios";
    time.timeZone = "UTC";
    i18n.defaultLocale = "en_US.UTF-8";
    users.mutableUsers = true;
    users.users.kirios.uid = 1000;
    # The initial account is locked; chpasswd writes only runtime /etc/shadow.
    # Mutable users preserve that password across activation and recovery boots.
    fileSystems = {
      "/" = {
        device = "${disk}-part2";
        fsType = "btrfs";
        options = [ "subvol=@root" ];
      };
      "/home" = {
        device = "${disk}-part2";
        fsType = "btrfs";
        options = [ "subvol=@home" ];
      };
      "/nix" = {
        device = "${disk}-part2";
        fsType = "btrfs";
        options = [ "subvol=@nix" ];
      };
      "/boot" = {
        device = "${disk}-part1";
        fsType = "vfat";
        options = [ "umask=0077" ];
      };
    };
    swapDevices = [ ];
    system.nixos.label = if cfg.recovery then "kirios-initial-recovery" else "kirios-installed";
    environment.etc."kirios/generation".text =
      if cfg.recovery then "initial-recovery\n" else "installed\n";
    services.getty.helpLine = "KiriOS VM system. Log in as kirios; sudo requires your password.";
  };
}
