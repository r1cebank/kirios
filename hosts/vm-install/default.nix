{ ... }:
{
  imports = [
    ../../modules/hardware/virtual-machine.nix
    ../../installer/profiles/vm-target.nix
  ];
  kirios = {
    core.enable = true;
    capabilities.enable = true;
    uefi.enable = true;
    virtualMachine.enable = true;
    vmTarget.enable = true;
  };
}
