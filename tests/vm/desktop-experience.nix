{ self }:
{ lib, pkgs, ... }:
let
  loginTest = (import ./desktop-login.nix { inherit self; }) { inherit lib pkgs; };
in
{
  name = "kirios-desktop-experience";
  nodes.machine = {
    imports = [ loginTest.nodes.machine ];
    # A real MPRIS player for the media widget. The product image ships none;
    # this is test instrumentation only.
    environment.systemPackages = [
      (pkgs.mpv.override { scripts = [ pkgs.mpvScripts.mpris ]; })
    ];
  };
  testScript = builtins.readFile ./desktop-experience.py;
}
