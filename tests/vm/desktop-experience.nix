{ self }:
{ lib, pkgs, ... }:
let
  loginTest = (import ./desktop-login.nix { inherit self; }) { inherit lib pkgs; };
in
{
  name = "kirios-desktop-experience";
  nodes.machine = {
    imports = [ loginTest.nodes.machine ];
  };
  testScript = builtins.readFile ./desktop-experience.py;
}
