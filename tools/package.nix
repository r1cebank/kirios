{ pkgs, src }:
pkgs.rustPlatform.buildRustPackage {
  pname = "kirios-tools";
  version = "0.1.0";
  inherit src;
  cargoLock.lockFile = ../Cargo.lock;
  strictDeps = true;
  KIRIOS_TIMEOUT = "${pkgs.coreutils}/bin/timeout";
  KIRIOS_NIX = "${pkgs.nix}/bin/nix";
  KIRIOS_LSBLK = "${pkgs.util-linux}/bin/lsblk";
  KIRIOS_CURL = "${pkgs.curl}/bin/curl";
  KIRIOS_NMCLI = "${pkgs.networkmanager}/bin/nmcli";
  KIRIOS_NMTUI = "${pkgs.networkmanager}/bin/nmtui";
  KIRIOS_TIMEDATECTL = "${pkgs.systemd}/bin/timedatectl";
  KIRIOS_DETECT_VIRT = "${pkgs.systemd}/bin/systemd-detect-virt";
  KIRIOS_GETENT = "${pkgs.glibc.getent}/bin/getent";
  meta = {
    description = "KiriOS read-only hardware, preflight and install-plan review tools";
    mainProgram = "kirictl";
    platforms = [
      "x86_64-linux"
      "aarch64-linux"
    ];
  };
}
