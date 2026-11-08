{
  config,
  lib,
  pkgs,
  modulesPath,
  ...
}:
let
  cfg = config.kirios.installer;
  arch = pkgs.stdenv.hostPlatform.uname.processor;
  fixedVm = pkgs.stdenv.hostPlatform.isx86_64;
  metadata = pkgs.writeText "kirios-installer-source.json" (
    builtins.toJSON (
      cfg.sourceMetadata
      // {
        system = pkgs.stdenv.hostPlatform.system;
        liveBootloader = "upstream-grub-efi";
        installedBootloader = "limine";
        secureBootSupported = false;
        installerStage = if fixedVm then "M1-06-vm-journal" else "M1-07-arm-console-unqualified";
      }
    )
  );
in
{
  imports = [ (modulesPath + "/installer/cd-dvd/installation-cd-minimal.nix") ];

  options.kirios.installer = {
    enable = lib.mkEnableOption "KiriOS development installation media";
    sourceMetadata = lib.mkOption {
      type = lib.types.attrs;
      description = "Public provenance supplied by the locked flake, without credentials or local paths.";
    };
    toolsPackage = lib.mkOption {
      type = lib.types.package;
      description = "Pinned Kiri Setup, kirictl and internal VM layout executor.";
    };
    sourceLock = lib.mkOption {
      type = lib.types.path;
      description = "Public flake lock matching the embedded metadata.";
    };
    sourceTree = lib.mkOption {
      type = lib.types.path;
      description = "Exact public development source tree matching the embedded NAR hash.";
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = builtins.elem pkgs.stdenv.hostPlatform.system [
          "x86_64-linux"
          "aarch64-linux"
        ];
        message = "KiriOS: the development ISO supports x86_64-linux and aarch64-linux only.";
      }
    ];

    system.nixos.distroName = "KiriOS";
    system.stateVersion = "26.05";
    networking.hostName = "kirios-live";
    networking.firewall.enable = true;
    services.openssh.enable = lib.mkForce false;
    # Do not auto-assemble attached RAID members in the rescue environment.
    boot.swraid.enable = lib.mkForce false;
    boot.zfs.forceImportRoot = false;
    boot.zfs.forceImportAll = false;
    boot.loader.timeout = lib.mkForce 3;
    boot.kernelParams = [
      (if pkgs.stdenv.hostPlatform.isx86_64 then "console=ttyS0,115200n8" else "console=ttyAMA0,115200n8")
    ];
    isoImage = {
      makeEfiBootable = true;
      makeBiosBootable = false;
      volumeID = "KIRIOS_${arch}";
    };
    image.baseName = lib.mkForce "kirios-installer-${arch}";
    nix.settings.experimental-features = [
      "nix-command"
      "flakes"
    ];

    environment.systemPackages = [
      cfg.toolsPackage
    ]
    ++ (with pkgs; [
      curl
      dnsutils
      jq
      openssl
      pciutils
      usbutils
      btrfs-progs
      gptfdisk
    ]);
    environment.etc = {
      "kirios/installer-source.json".source = metadata;
      "kirios/installer-help.txt".source = pkgs.writeText "kirios-installer-help.txt" (
        builtins.readFile ./help.txt
        + "\n"
        + (
          if fixedVm then
            builtins.readFile ./vm-help.txt
          else
            ''
              ARM64 status: console diagnostics only; runtime plan review is unqualified.
              ARM ISO build/UEFI boot and installation are not qualified.
              This package has no KiriOS format/install executor or helper sudo allowlist.
              A valid arm-vm plan does not authorize writes or prove installation support.
              ARM plan syntax fixtures exist; live plan validation/review refuses ARM.
              Native ARM64 Linux acceptance is required before enabling ARM writes.
            ''
        )
      );
      "kirios/installer-flake.lock".source = cfg.sourceLock;
      "kirios/install-source".source = cfg.sourceTree;
    };
    environment.loginShellInit = ''
      if [ "$(tty)" = /dev/tty1 ] && [ "$(id -un)" = nixos ]; then
        ${cfg.toolsPackage}/bin/kirios-setup
      fi
    '';
    system.build.kiriosInstallerMetadata = metadata;
    systemd.tmpfiles.rules = [ "d /run/kirios-installer 0700 root root -" ];
    # The bounded plan uses stdin; consent is read from the original /dev/tty.
    # An extra sudo PTY separates that terminal from the caller's keyboard.
    security.sudo.extraConfig = lib.optionalString pkgs.stdenv.hostPlatform.isx86_64 ''
      Defaults!${cfg.toolsPackage}/libexec/kirios-vm-format !use_pty
      Defaults!${cfg.toolsPackage}/libexec/kirios-vm-install !use_pty
    '';
    security.sudo.extraRules = lib.optionals pkgs.stdenv.hostPlatform.isx86_64 [
      {
        users = [ "nixos" ];
        commands = [
          {
            command = "${cfg.toolsPackage}/libexec/kirios-vm-install \"\"";
            options = [
              "NOPASSWD"
              "NOSETENV"
            ];
          }
          {
            command = "${cfg.toolsPackage}/libexec/kirios-vm-format \"\"";
            options = [
              "NOPASSWD"
              "NOSETENV"
            ];
          }
        ];
      }
    ];
    services.getty.helpLine = lib.mkForce ''
      KiriOS development console image (${arch}).
      Local nixos/root accounts have empty passwords; nixos has passwordless sudo.
      SSH is disabled. Secure Boot must be disabled.
      Run kirios-setup for no-write checks; kirictl hardware probe --json for diagnostics.
      ${
        if fixedVm then
          "Fixed x86_64 VM only: --install-vm-plan FILE."
        else
          "ARM64 installation is unqualified; KiriOS disk writes are disabled."
      }
      Kiri Setup starts on tty1.
      Read: cat /etc/kirios/installer-help.txt
    '';
  };
}
