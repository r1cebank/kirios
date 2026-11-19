# Developer host: KiriOS desktop in a Parallels Desktop ARM64 VM on Apple
# silicon. Installed only by the developer ISO in installer/parallels; the
# product installer keeps its fixed QEMU fixture. Not a qualified target.
{ ... }:
{
  networking.hostName = "kirios-parallels";
  boot.initrd.availableKernelModules = [
    "ahci"
    "sd_mod"
    "nvme"
    "xhci_pci"
    "usbhid"
    "virtio_pci"
    "virtio_blk"
    "virtio_scsi"
    "virtio_net"
  ];
  boot.kernelModules = [ "virtio_gpu" ];
  time.timeZone = "UTC";
  i18n.defaultLocale = "en_US.UTF-8";
  users.mutableUsers = true;
  users.users.kirios.uid = 1000;
  # The developer installer creates these labels. The kirios account stays
  # locked until its password is set at install time; nothing is in the store.
  fileSystems = {
    "/" = {
      device = "/dev/disk/by-label/KIRIOS_ROOT";
      fsType = "btrfs";
      options = [ "subvol=@root" ];
    };
    "/home" = {
      device = "/dev/disk/by-label/KIRIOS_ROOT";
      fsType = "btrfs";
      options = [ "subvol=@home" ];
    };
    "/nix" = {
      device = "/dev/disk/by-label/KIRIOS_ROOT";
      fsType = "btrfs";
      options = [ "subvol=@nix" ];
    };
    "/boot" = {
      device = "/dev/disk/by-label/KIRIOS_ESP";
      fsType = "vfat";
    };
  };
  swapDevices = [ ];
  kirios = {
    core.enable = true;
    capabilities.enable = true;
    uefi.enable = true;
    desktop.enable = true;
    profile = {
      enable = true;
      # The committed example stage, so the profile can be tried by hand.
      users.kirios.stage = ../../tests/fixtures/profile/stages/personal;
    };
  };
}
