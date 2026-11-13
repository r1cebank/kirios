{ self }:
{ lib, pkgs, ... }:
{
  name = "kirios-desktop";
  nodes.machine = {
    imports = [
      self.nixosModules.core
      self.nixosModules.capabilities
      self.nixosModules.uefi
      self.nixosModules.desktop
      self.inputs.home-manager.nixosModules.home-manager
      ../../hosts/vm-test
    ];
    kirios.templateStorage.enable = lib.mkForce false;
    kirios.desktop.enable = true;
    # Preserve the independent manual-login/session and five-minute idle gate.
    kirios.desktop.greeter.enable = false;
    # These historical regression drivers exercise their original surfaces.
    # First-run Welcome is qualified separately with the option enabled.
    home-manager.users.kirios.kirios.desktop.welcome.enable = lib.mkDefault false;
    # Only the test driver's root control channel is instrumentation. Console
    # login and screen unlock use a password generated inside the running VM.
    services.getty.autologinUser = lib.mkForce null;
    boot.loader.timeout = lib.mkForce 1;
    environment.systemPackages = with pkgs; [
      python3
      glib
      jq
      mesa-demos
      xmessage
      xdpyinfo
    ];
    virtualisation = {
      fileSystems."/boot".options = self.nixosConfigurations.vm-test.config.fileSystems."/boot".options;
      useBootLoader = true;
      useEFIBoot = true;
      directBoot.enable = false;
      memorySize = 4096;
      cores = 4;
      diskSize = 12288;
      graphics = true;
      qemu.options = [
        "-vga virtio"
        "-device intel-hda"
        "-device hda-duplex,audiodev=kirios_audio"
        "-audiodev driver=none,id=kirios_audio"
      ];
    };
  };

  testScript = builtins.readFile ./desktop.py;
}
