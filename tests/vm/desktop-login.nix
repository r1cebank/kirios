{ self }:
{ lib, pkgs, ... }:
let
  sessionTest = (import ./desktop.nix { inherit self; }) { inherit lib pkgs; };
in
{
  name = "kirios-desktop-login";
  nodes.machine = {
    imports = [ sessionTest.nodes.machine ];
    kirios.desktop.greeter.enable = lib.mkForce true;
  };
  testScript = builtins.readFile ./desktop-login.py;
}
