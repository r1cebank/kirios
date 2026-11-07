{
  imports = [ ../../modules/hardware/template-storage.nix ];
  networking.hostName = "kirios-xps";
  kirios = {
    core.enable = true;
    capabilities.enable = true;
    uefi.enable = true;
    templateStorage.enable = true;
  };
}
