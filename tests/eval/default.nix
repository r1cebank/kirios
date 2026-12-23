{ pkgs, self }:
let
  lib = pkgs.lib;
  hosts = lib.getAttrs [
    "vm-test"
    "arm-vm"
    "xps"
    "thinkstation"
  ] self.nixosConfigurations;
  installers = map (name: self.nixosConfigurations.${name}.config) [
    "installer-x86_64"
    "installer-aarch64"
  ];
  layouts =
    map
      (
        system:
        (self.inputs.nixpkgs.lib.nixosSystem {
          modules = [
            self.inputs.disko.nixosModules.disko
            self.nixosModules.vmLayout
            {
              nixpkgs.hostPlatform = system;
              kirios.vmLayout.enable = true;
            }
          ];
        }).config
      )
      [
        "x86_64-linux"
        "aarch64-linux"
      ];
  # Remove string context: evaluation must not build other architectures.
  paths = lib.mapAttrs (
    _: host: builtins.unsafeDiscardStringContext host.config.system.build.toplevel.drvPath
  ) hosts;
  rejected =
    host: module: message:
    let
      candidate = (host.extendModules { modules = [ module ]; }).config;
    in
    lib.any (item: !item.assertion && item.message == message) candidate.assertions
    && !(builtins.tryEval candidate.system.build.toplevel.drvPath).success;
  results = {
    inherit paths;
    desktopInstallationBoundary =
      let
        current = self.nixosConfigurations.vm-desktop-install.config;
        recovery = self.nixosConfigurations.vm-desktop-recovery.config;
        media = self.nixosConfigurations.installer-desktop-x86_64.config;
      in
      current.kirios.vmTarget.enable
      && current.kirios.desktop.enable
      && current.programs.firefox.policies.DisableTelemetry
      && !current.services.pipewire.extraConfig.pipewire."90-kirios-x11-bell"."context.properties"."module.x11.bell"
      && recovery.kirios.desktop.enable
      && recovery.kirios.vmTarget.recovery
      && !current.kirios.vmTarget.recovery
      && current.fileSystems == self.nixosConfigurations.vm-install.config.fileSystems
      && current.users.mutableUsers
      && current.users.users.kirios.uid == 1000
      && media.kirios.installer.installationProfile == "desktop"
      &&
        self.nixosConfigurations.installer-x86_64.config.kirios.installer.installationProfile == "console"
      &&
        self.nixosConfigurations.installer-aarch64.config.kirios.installer.installationProfile == "console"
      && !(self.packages.aarch64-linux ? desktop-iso)
      && builtins.isString (builtins.unsafeDiscardStringContext current.system.build.toplevel.drvPath)
      && builtins.isString (builtins.unsafeDiscardStringContext recovery.system.build.toplevel.drvPath);
    desktopProfiles =
      lib.all
        (
          name:
          let
            c = self.nixosConfigurations.${name}.config;
            h = c.home-manager.users.${c.kirios.core.userName};
          in
          c.kirios.desktop.enable
          && c.programs.hyprland.enable
          && c.programs.hyprland.withUWSM
          && c.programs.hyprland.xwayland.enable
          && c.programs.uwsm.enable
          && !h.wayland.windowManager.hyprland.systemd.enable
          && h.wayland.windowManager.hyprland.package == null
          && h.services.hypridle.enable
          && !h.programs.hyprlock.settings.input-field.fade_on_empty
          && h.services.hypridle.systemdTarget == "graphical-session.target"
          && h.programs.quickshell.enable
          && !h.programs.quickshell.systemd.enable
          && h.systemd.user.services.kirios-shell.Unit.PartOf == [ "graphical-session.target" ]
          && h.systemd.user.services.kirios-shell.Unit.Requisite == [ "graphical-session.target" ]
          && h.systemd.user.services.kirios-shell.Install.WantedBy == [ "graphical-session.target" ]
          && lib.hasInfix "preferences init --json" h.systemd.user.services.kirios-shell.Service.ExecStartPre
          && !(h.xdg.configFile ? "kirios/preferences.json")
          && h.kirios.desktop.welcome.enable
          && !(h.home.file ? ".local/state/kirios/welcome.json")
          && c.environment.etc."xdg/kirios/defaults.json".source == ../../desktop/theme/defaults.json
          && c.security.pam.services ? hyprlock
          && c.security.pam.services ? kirios-lock
          && c.services.pipewire.enable
          && c.services.pipewire.pulse.enable
          && c.services.pipewire.wireplumber.enable
          && !c.services.pulseaudio.enable
          && c.xdg.portal.enable
          && c.programs.firefox.enable
          && c.programs.thunar.enable
          && c.services.greetd.enable
          && c.services.greetd.useTextGreeter
          && c.services.greetd.settings.default_session.user == "greeter"
          && !(c.services.greetd.settings ? initial_session)
          && !c.security.pam.services.greetd.allowNullPassword
          && c.services.getty.autologinUser == null
          && !c.services.openssh.enable
          && builtins.isString (builtins.unsafeDiscardStringContext c.system.build.toplevel.drvPath)
        )
        [
          "vm-desktop"
          "arm-vm-desktop"
        ];
    desktopOptIn = lib.all (name: !self.nixosConfigurations.${name}.config.kirios.desktop.enable) [
      "vm-test"
      "arm-vm"
      "xps"
      "thinkstation"
      "vm-install"
      "arm-vm-install"
    ];
    duplicateSessionRejected = rejected self.nixosConfigurations.vm-desktop {
      home-manager.users.kirios.wayland.windowManager.hyprland.systemd.enable = lib.mkForce true;
    } "KiriOS: UWSM must be the sole Hyprland session manager.";
    greeterAutologinRejected = rejected self.nixosConfigurations.vm-desktop {
      services.greetd.settings.initial_session = {
        user = "kirios";
        command = "Hyprland";
      };
    } "KiriOS: the desktop greeter requires password login, without an initial autologin session.";
    recoveryAutologinRejected = rejected self.nixosConfigurations.vm-desktop {
      services.getty.autologinUser = "kirios";
    } "KiriOS: the desktop recovery console must require login.";
    duplicateShellRejected =
      rejected self.nixosConfigurations.vm-desktop
        {
          home-manager.users.kirios.programs.quickshell.systemd.enable = lib.mkForce true;
        }
        "KiriOS: Kiri Shell requires its single session-bound service; disable the generic Quickshell service.";
    shellOptOut =
      let
        c =
          (self.nixosConfigurations.vm-desktop.extendModules {
            modules = [ { home-manager.users.kirios.kirios.desktop.shell.enable = false; } ];
          }).config;
        h = c.home-manager.users.kirios;
      in
      !(h.systemd.user.services ? kirios-shell)
      && !h.programs.quickshell.enable
      && c.programs.hyprland.withUWSM
      && builtins.isString (builtins.unsafeDiscardStringContext c.system.build.toplevel.drvPath);
    vmLayoutContract = lib.all (
      config:
      let
        disk = config.disko.devices.disk.kirios;
        parts = disk.content.partitions;
      in
      disk.device == "/dev/sda"
      && disk.content.type == "gpt"
      && parts.ESP.size == "1G"
      && parts.ESP.type == "EF00"
      && parts.ESP.device == "/dev/sda1"
      && parts.ESP.content.format == "vfat"
      && parts.root.device == "/dev/sda2"
      && parts.root.size == "100%"
      && parts.root.content.type == "btrfs"
      &&
        builtins.attrNames parts.root.content.subvolumes == [
          "@home"
          "@nix"
          "@root"
        ]
      && !config.disko.enableConfig
      && config.disko.checkScripts
    ) layouts;
    installedVmContract =
      lib.all
        (
          names:
          let
            c = self.nixosConfigurations.${builtins.elemAt names 0}.config;
            r = self.nixosConfigurations.${builtins.elemAt names 1}.config;
          in
          c.kirios.vmTarget.enable
          && !c.kirios.vmTarget.recovery
          && r.kirios.vmTarget.recovery
          && c.users.mutableUsers
          && c.users.users.kirios.uid == 1000
          && c.users.users.kirios.hashedPassword == null
          && c.users.users.kirios.password == null
          && c.security.sudo.wheelNeedsPassword
          && !c.services.openssh.enable
          && c.services.getty.autologinUser == null
          && c.boot.loader.limine.enable
          && c.boot.loader.limine.efiInstallAsRemovable
          && c.fileSystems."/".fsType == "btrfs"
          && c.fileSystems."/".device == "/dev/disk/by-id/scsi-0QEMU_QEMU_HARDDISK_KIRIOS_TARGET_01-part2"
          && builtins.elem "subvol=@root" c.fileSystems."/".options
        )
        [
          [
            "vm-install"
            "vm-recovery"
          ]
          [
            "arm-vm-install"
            "arm-vm-recovery"
          ]
        ];
    vmInstallArchitectureGate = lib.all (system: self.packages.${system}.kirictl ? KIRIOS_VM_INSTALL) [
      "x86_64-linux"
      "aarch64-linux"
    ];
    vmFormatArchitectureGate = lib.all (system: self.packages.${system}.kirictl ? KIRIOS_DISKO_FORMAT) [
      "x86_64-linux"
      "aarch64-linux"
    ];
    armInstallerBoundary =
      let
        c = self.nixosConfigurations.installer-aarch64.config;
        rules = builtins.filter (rule: builtins.elem "nixos" rule.users) c.security.sudo.extraRules;
      in
      builtins.length rules == 1
      && builtins.length (builtins.head rules).commands == 2
      && lib.all (
        command:
        lib.hasInfix "/libexec/kirios-vm-" command.command
        && lib.hasSuffix " \"\"" command.command
        &&
          command.options == [
            "NOPASSWD"
            "NOSETENV"
          ]
      ) (builtins.head rules).commands
      && lib.hasInfix "!use_pty" c.security.sudo.extraConfig
      && builtins.elem "console=ttyAMA0,115200n8" c.boot.kernelParams
      && lib.hasInfix "Fixed disposable aarch64 VM only" c.services.getty.helpLine;
    armSmokeCheck =
      lib.all
        (
          name:
          self.checks.aarch64-linux.${name}.system == "aarch64-linux"
          && builtins.elem "kvm" self.checks.aarch64-linux.${name}.requiredSystemFeatures
        )
        [
          "installer-iso-boot"
          "installer-preflight"
          "installer-plan"
          "installer-format"
          "installer-install"
          "installer-failures"
        ];
    installerPaths = map (
      config: builtins.unsafeDiscardStringContext config.system.build.isoImage.drvPath
    ) installers;
    installerDefaults = lib.all (
      config:
      config.kirios.installer.enable
      && config.isoImage.makeEfiBootable
      && !config.isoImage.makeBiosBootable
      && !config.services.openssh.enable
      && !config.boot.loader.limine.enable
      && !config.boot.swraid.enable
      && !config.boot.zfs.forceImportRoot
      && !config.boot.zfs.forceImportAll
      && config.networking.firewall.enable
      && config.kirios.installer.sourceMetadata.lockSha256 == builtins.hashFile "sha256" ../../flake.lock
      && toString config.kirios.installer.sourceTree == toString self
      &&
        config.kirios.installer.sourceMetadata.nixpkgsFlakeSha256
        == builtins.hashFile "sha256" "${self.inputs.nixpkgs}/flake.nix"
    ) installers;
    armSteamRejected = rejected hosts.arm-vm {
      programs.steam.enable = true;
    } "KiriOS: Steam requires x86_64-linux and verified graphics.";
    armNvidiaRejected = rejected hosts.arm-vm {
      services.xserver.videoDrivers = [ "nvidia" ];
      hardware.nvidia.open = true;
    } "KiriOS: NVIDIA requires x86_64-linux and verified NVIDIA hardware.";
    armExperimentalRejected = rejected hosts.arm-vm {
      kirios.capabilities.allowExperimentalKernel = true;
    } "KiriOS: experimental kernels are restricted to x86_64-linux.";
    unknownX86SteamRejected = rejected hosts.vm-test {
      programs.steam.enable = true;
    } "KiriOS: Steam requires x86_64-linux and verified graphics.";
    unknownX86NvidiaRejected = rejected hosts.vm-test {
      services.xserver.videoDrivers = [ "nvidia" ];
      hardware.nvidia.open = true;
    } "KiriOS: NVIDIA requires x86_64-linux and verified NVIDIA hardware.";
    baselineChangeRejected = rejected hosts.vm-test {
      boot.kernelPackages = pkgs.linuxPackages_latest;
    } "KiriOS: a nonbaseline kernel requires the experimental-kernel flag and recovery testing.";
    profileOptIn = lib.all (
      host:
      !host.config.kirios.profile.enable && !(host.config.environment.etc ? "kirios/profiles/kirios.json")
    ) (builtins.attrValues hosts);
    # The same stage evaluates on both architectures; every catalogued package
    # is available on both, so nothing is excluded.
    profileBound =
      lib.all
        (
          host:
          let
            stage = ../fixtures/profile/stages/personal;
            manifest = lib.importJSON (stage + "/manifest.json");
            c =
              (host.extendModules {
                modules = [
                  {
                    kirios.profile = {
                      enable = true;
                      users.kirios.stage = stage;
                    };
                  }
                ];
              }).config;
            h = c.home-manager.users.kirios;
            record = builtins.fromJSON c.environment.etc."kirios/profiles/kirios.json".text;
            names = map lib.getName h.home.packages;
          in
          builtins.elem "ripgrep" names
          && builtins.elem "jq" names
          &&
            builtins.attrNames (
              lib.filterAttrs (
                n: _: lib.hasPrefix ".config/nvim/" n || lib.hasPrefix ".config/git/" n
              ) h.home.file
            ) == [
              ".config/git/config"
              ".config/nvim/init.lua"
            ]
          &&
            record == {
              schemaVersion = 1;
              user = "kirios";
              name = "personal";
              inherit (manifest) contentSha256 revision;
              privateRevision = null;
              host = null;
              packages = [
                "jq"
                "ripgrep"
              ];
              excludedPackages = [ ];
              targets = [
                ".config/git/config"
                ".config/nvim/init.lua"
              ];
            }
          && c.environment.etc."kirios/profiles/kirios.json".mode == "0444"
          && builtins.isString (builtins.unsafeDiscardStringContext c.system.build.toplevel.drvPath)
        )
        [
          hosts.vm-test
          hosts.arm-vm
        ];
    profileCatalogueAvailable =
      let
        catalogue = lib.importJSON ../../contracts/profile-catalogue.json;
      in
      lib.all
        (
          system:
          let
            set = self.inputs.nixpkgs.legacyPackages.${system};
          in
          lib.all (
            attribute: set ? ${attribute} && lib.meta.availableOn set.stdenv.hostPlatform set.${attribute}
          ) (builtins.attrValues catalogue.packages)
        )
        [
          "x86_64-linux"
          "aarch64-linux"
        ];
    profileRequiresEnable = rejected hosts.vm-test {
      kirios.profile.users.kirios.stage = ../fixtures/profile/stages/personal;
    } "kirios.profile.users is set but kirios.profile.enable is false.";
    profileHostileStagesRejected =
      let
        refused =
          name: rules:
          rejected hosts.vm-test {
            kirios.profile = {
              enable = true;
              users.kirios.stage = ../fixtures/profile/hostile-stages + "/${name}";
            };
          } "KiriOS profile for kirios refused: ${lib.concatStringsSep "; " rules}.";
        files = [
          "files are allowed, present and match their hashes"
          "targets are unique and not nested"
        ];
      in
      refused "reserved-target" files
      && refused "tampered-file" files
      && refused "unknown-package" [ "packages are catalogued and unique" ]
      && refused "extra-field" [ "manifest has exactly the v1 fields" ];
    # One shared profile staged for two machines: each accepts its own stage,
    # with the common part and its own additions, and refuses the other's.
    profileHosts =
      let
        bind = stage: {
          kirios.profile = {
            enable = true;
            users.kirios.stage = ../fixtures/profile/stages + "/${stage}";
          };
        };
        nvim =
          stage:
          (lib.findFirst (f: f.target == ".config/nvim/init.lua") null
            (lib.importJSON (../fixtures/profile/stages + "/${stage}/manifest.json")).files
          ).sha256;
        accepted =
          host: stage: hostName: packages:
          let
            c = (host.extendModules { modules = [ (bind stage) ]; }).config;
            record = builtins.fromJSON c.environment.etc."kirios/profiles/kirios.json".text;
          in
          record.host == hostName
          && record.packages == packages
          && builtins.isString (builtins.unsafeDiscardStringContext c.system.build.toplevel.drvPath);
        message = "KiriOS profile for kirios refused: stage was made for this host.";
      in
      accepted hosts.vm-test "shared" "kirios-vm" [
        "btop"
        "jq"
        "ripgrep"
      ]
      && accepted hosts.arm-vm "shared-arm" "kirios-arm-vm" [
        "jq"
        "ripgrep"
      ]
      && nvim "shared" != nvim "shared-arm"
      && rejected hosts.arm-vm (bind "shared") message
      && rejected hosts.vm-test (bind "shared-arm") message;
    profileUnknownUserRejected = rejected hosts.vm-test {
      kirios.profile = {
        enable = true;
        users.nobody-here.stage = ../fixtures/profile/stages/personal;
      };
    } "KiriOS profile for nobody-here refused: user is a normal local user.";
    armSafeDefaults =
      !hosts.arm-vm.config.programs.steam.enable
      && !(builtins.elem "nvidia" hosts.arm-vm.config.services.xserver.videoDrivers)
      && hosts.arm-vm.config.boot.loader.limine.efiSupport;
    lockedAccounts = lib.all (
      host:
      host.config.users.users.kirios.password == null
      && host.config.users.users.kirios.hashedPassword == null
      && !host.config.services.openssh.enable
    ) (builtins.attrValues hosts);
  };
  passed = lib.all (name: results.${name}) (
    builtins.filter (
      name:
      !(builtins.elem name [
        "paths"
        "installerPaths"
      ])
    ) (builtins.attrNames results)
  );
in
assert passed;
pkgs.writeText "kirios-evaluation.json" (builtins.toJSON results)
