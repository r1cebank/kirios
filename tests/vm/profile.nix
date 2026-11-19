{ self }:
{ lib, ... }:
let
  stages = ../fixtures/profile/stages;
in
{
  name = "kirios-profile";
  nodes.machine = {
    imports = [
      self.nixosModules.core
      self.nixosModules.capabilities
      self.nixosModules.uefi
      self.nixosModules.profile
      self.inputs.home-manager.nixosModules.home-manager
      ../../hosts/vm-test
    ];
    kirios.templateStorage.enable = lib.mkForce false;
    kirios.profile = {
      enable = true;
      users.kirios.stage = stages + "/personal";
    };
    # A later stage for the same user, and one that collides with a file the
    # user created by hand. Switched with `switch-to-configuration test`.
    specialisation.updated.configuration.kirios.profile.users.kirios.stage = lib.mkForce (
      stages + "/updated"
    );
    specialisation.collides.configuration.kirios.profile.users.kirios.stage = lib.mkForce (
      stages + "/collides"
    );
    boot.loader.timeout = lib.mkForce 1;
    virtualisation = {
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
    stages = "${stages}"
  ''
  + builtins.readFile ./profile.py;
}
