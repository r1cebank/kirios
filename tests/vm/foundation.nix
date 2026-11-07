{ self }:
{ lib, ... }:
{
  name = "kirios-foundation";
  nodes.machine = { ... }: {
    imports = [
      self.nixosModules.core
      self.nixosModules.capabilities
      self.nixosModules.uefi
      self.inputs.home-manager.nixosModules.home-manager
      ../../hosts/vm-test
    ];
    # Test instrumentation only: no passwords or SSH credentials in the image.
    kirios.templateStorage.enable = lib.mkForce false;
    services.getty.autologinUser = "kirios";
    boot.loader.timeout = lib.mkForce 1;
    virtualisation = {
      # qemu-vm replaces fileSystems; preserve the actual host's ESP policy.
      fileSystems."/boot".options = self.nixosConfigurations.vm-test.config.fileSystems."/boot".options;
      useBootLoader = true;
      useEFIBoot = true;
      directBoot.enable = false;
      memorySize = 2048;
      cores = 2;
      diskSize = 8192;
      graphics = false;
    };
  };
  testScript = ''
    machine.start(allow_reboot=True)
    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("NetworkManager.service")
    machine.wait_for_unit("home-manager-kirios.service")
    machine.succeed("test -d /sys/firmware/efi")
    machine.succeed("test $(stat -c %a /boot) = 700")
    machine.succeed("test -s /boot/EFI/BOOT/BOOTX64.EFI")
    machine.succeed("grep -q KiriOS /boot/limine/limine.conf")
    machine.succeed("grep -q 'protocol: linux' /boot/limine/limine.conf")
    machine.succeed("test $(stat -c %U /home/kirios) = kirios")
    machine.wait_until_succeeds("nmcli -t -f STATE general | grep -E '^connected'", timeout=90)
    machine.succeed("ip -4 route show default | grep default")
    machine.succeed("ping -c 2 -W 3 10.0.2.2")
    machine.wait_until_succeeds("loginctl list-sessions --no-legend | grep kirios")
    machine.succeed("systemctl is-active getty@tty1.service")
    machine.fail("systemctl is-active sshd.service")
    machine.succeed("test $(uname -m) = x86_64")
    machine.succeed("cat /etc/kirios/foundation.json")
    machine.copy_from_vm("/boot/limine/limine.conf")
    machine.succeed("nmcli device show > /tmp/network.txt")
    machine.copy_from_vm("/tmp/network.txt")
    machine.reboot()
    machine.wait_for_unit("multi-user.target")
    machine.succeed("test -d /sys/firmware/efi")
    machine.wait_until_succeeds("nmcli -t -f STATE general | grep -E '^connected'", timeout=90)
    machine.succeed("ping -c 2 -W 3 10.0.2.2")
    machine.shutdown()
  '';
}
