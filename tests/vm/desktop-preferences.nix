{ self }:
{ lib, pkgs, ... }:
let
  loginTest = (import ./desktop-login.nix { inherit self; }) { inherit lib pkgs; };
in
{
  name = "kirios-desktop-preferences";
  nodes.machine = {
    imports = [ loginTest.nodes.machine ];
    # A separately built integrated Home Manager generation changes a
    # declarative file, while the mutable preferences must retain their bytes.
    specialisation.preferences-rebuild.configuration.home-manager.users.kirios.home.file.".local/share/kirios-activation-marker".text =
      "M2-04 alternate generation\n";
  };
  testScript = builtins.readFile ./desktop-preferences.py;
}
