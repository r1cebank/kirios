{
  pkgs,
  src,
  formatScript ? null,
  installScript ? null,
  desktopInstall ? false,
}:
pkgs.rustPlatform.buildRustPackage {
  pname = "kirios-tools";
  version = "0.1.0";
  inherit src;
  cargoLock.lockFile = ../Cargo.lock;
  strictDeps = true;
  KIRIOS_TIMEOUT = "${pkgs.coreutils}/bin/timeout";
  KIRIOS_GIT = "${pkgs.gitMinimal}/bin/git";
  KIRIOS_SSH = "${pkgs.openssh}/bin/ssh";
  KIRIOS_AGE = "${pkgs.age}/bin/age";
  KIRIOS_AGE_KEYGEN = "${pkgs.age}/bin/age-keygen";
  KIRIOS_NIX = "${pkgs.nix}/bin/nix";
  KIRIOS_LSBLK = "${pkgs.util-linux}/bin/lsblk";
  KIRIOS_CURL = "${pkgs.curl}/bin/curl";
  KIRIOS_NMCLI = "${pkgs.networkmanager}/bin/nmcli";
  KIRIOS_NMTUI = "${pkgs.networkmanager}/bin/nmtui";
  KIRIOS_TIMEDATECTL = "${pkgs.systemd}/bin/timedatectl";
  KIRIOS_SYSTEMCTL = "${pkgs.systemd}/bin/systemctl";
  KIRIOS_DETECT_VIRT = "${pkgs.systemd}/bin/systemd-detect-virt";
  KIRIOS_GETENT = "${pkgs.glibc.getent}/bin/getent";
  env =
    pkgs.lib.optionalAttrs (formatScript != null) {
      KIRIOS_DISKO_FORMAT = "${formatScript}/bin/disko-format";
    }
    // pkgs.lib.optionalAttrs (installScript != null) {
      KIRIOS_VM_INSTALL = "${installScript}/bin/kirios-install-fixed-vm";
    }
    // pkgs.lib.optionalAttrs desktopInstall {
      KIRIOS_VM_DESKTOP = "true";
    };
  postInstall = ''
    mkdir -p "$out/libexec"
    mv "$out/bin/kirios-vm-format" "$out/bin/kirios-vm-install" "$out/libexec/"
  '';
  meta = {
    description = "KiriOS diagnostics, plan review and internal disposable-VM layout executor";
    mainProgram = "kirictl";
    platforms = [
      "x86_64-linux"
      "aarch64-linux"
    ];
  };
}
