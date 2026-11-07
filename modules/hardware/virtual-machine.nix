{
  config,
  lib,
  modulesPath,
  ...
}:
{
  imports = [ (modulesPath + "/profiles/qemu-guest.nix") ];
  options.kirios.virtualMachine.enable = lib.mkEnableOption "generic KiriOS virtio VM hardware";
  config = lib.mkIf config.kirios.virtualMachine.enable {
    boot.initrd.availableKernelModules = [
      "virtio_pci"
      "virtio_blk"
      "virtio_scsi"
      "virtio_net"
    ];
    boot.kernelParams = [
      (
        if config.nixpkgs.hostPlatform.system == "aarch64-linux" then
          "console=ttyAMA0,115200"
        else
          "console=ttyS0,115200"
      )
    ];
  };
}
