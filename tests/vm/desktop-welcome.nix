{ self }:
{ lib, pkgs, ... }:
let
  loginTest = (import ./desktop-login.nix { inherit self; }) { inherit lib pkgs; };
in
{
  name = "kirios-desktop-welcome";
  nodes.machine = {
    imports = [ loginTest.nodes.machine ];
    home-manager.users.kirios.kirios.desktop.welcome.enable = lib.mkForce true;
    specialisation.welcome-rebuild.configuration.home-manager.users.kirios.home.file.".local/share/kirios-welcome-activation-marker".text =
      "M2-05 alternate generation\n";
  };
  testScript = builtins.readFile ./desktop-welcome.py;
}
