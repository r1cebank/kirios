{ self }:
{ lib, pkgs, ... }:
let
  sessionTest = (import ./desktop-login.nix { inherit self; }) { inherit lib pkgs; };
in
{
  name = "kirios-desktop-shell";
  nodes.machine = {
    imports = [ sessionTest.nodes.machine ];
    # Deterministic startup/stop conflict qualification for the product logout.
    systemd.user.services.xdg-desktop-portal.serviceConfig.ExecStartPre = [
      "${pkgs.coreutils}/bin/sleep 8"
    ];
  };
  testScript = builtins.readFile ./desktop-shell.py;
}
