{
  imports = [
    ../../modules/hardware/virtual-machine.nix
    ../../modules/hardware/template-storage.nix
  ];
  networking.hostName = "kirios-arm-vm";
  kirios = {
    core.enable = true;
    capabilities.enable = true;
    uefi.enable = true;
    virtualMachine.enable = true;
    templateStorage.enable = true;
  };
}
