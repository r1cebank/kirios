{ config, lib, ... }:
{
  options.kirios.vmLayout.enable = lib.mkEnableOption "fixed disposable-VM GPT/ESP/Btrfs layout";
  config = lib.mkIf config.kirios.vmLayout.enable {
    disko.enableConfig = false;
    disko.checkScripts = true;
    disko.devices.disk.kirios = {
      type = "disk";
      device = "/dev/sda";
      content = {
        type = "gpt";
        partitions = {
          ESP = {
            priority = 1;
            size = "1G";
            type = "EF00";
            device = "/dev/sda1";
            content = {
              type = "filesystem";
              format = "vfat";
              extraArgs = [
                "-F"
                "32"
                "-n"
                "KIRIOS_ESP"
              ];
              mountpoint = "/boot";
              mountOptions = [ "umask=0077" ];
            };
          };
          root = {
            priority = 2;
            size = "100%";
            device = "/dev/sda2";
            content = {
              type = "btrfs";
              extraArgs = [
                "-L"
                "KIRIOS_ROOT"
              ];
              subvolumes = {
                "@root".mountpoint = "/";
                "@home".mountpoint = "/home";
                "@nix".mountpoint = "/nix";
              };
            };
          };
        };
      };
    };
  };
}
