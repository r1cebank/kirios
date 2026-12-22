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
    # The logout step asks for a longer delay, so a loaded host cannot let the
    # portal finish starting before all five stop attempts are refused.
    systemd.user.services.xdg-desktop-portal.serviceConfig.ExecStartPre = [
      (pkgs.writeShellScript "kirios-test-portal-delay" ''
        if [ -e "$XDG_RUNTIME_DIR/kirios-test-slow-portal" ]; then
          exec ${pkgs.coreutils}/bin/sleep 60
        fi
        exec ${pkgs.coreutils}/bin/sleep 8
      '')
    ];
  };
  testScript = builtins.readFile ./desktop-shell.py;
}
