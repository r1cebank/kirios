{ config, lib, ... }:
{
  options.kirios.templateStorage.enable = lib.mkEnableOption "evaluation-only filesystem placeholders";
  config = lib.mkIf config.kirios.templateStorage.enable {
    # Labels describe a future layout, never an observed physical disk.
    fileSystems = {
      "/" = {
        device = "/dev/disk/by-label/KIRIOS_ROOT";
        fsType = "ext4";
      };
      "/boot" = {
        device = "/dev/disk/by-label/KIRIOS_ESP";
        fsType = "vfat";
      };
    };
    warnings = [
      "KiriOS evaluation template: replace storage and qualify hardware before deployment."
    ];
  };
}
