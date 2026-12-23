{
  description = "KiriOS: a conservative, declarative NixOS foundation";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";
    home-manager = {
      url = "github:nix-community/home-manager/release-26.05";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    disko = {
      url = "github:nix-community/disko/cedd626e11b635470fa6f9fdb8ad79b0075dd7f9";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    inputs@{
      self,
      nixpkgs,
      home-manager,
      ...
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
      mkLayout =
        system:
        nixpkgs.lib.nixosSystem {
          modules = [
            inputs.disko.nixosModules.disko
            self.nixosModules.vmLayout
            {
              nixpkgs.hostPlatform = system;
              kirios.vmLayout.enable = true;
            }
          ];
        };
      mkVmTarget =
        system: recovery:
        (mkHost "vm-install" system).extendModules {
          modules = [ { kirios.vmTarget.recovery = recovery; } ];
        };
      mkTools = system: mkToolsFor system false;
      mkDesktopTarget =
        recovery:
        (mkVmTarget "x86_64-linux" recovery).extendModules {
          modules = [ { kirios.desktop.enable = true; } ];
        };
      mkToolsFor =
        system: desktop:
        import ./tools/package.nix {
          pkgs = nixpkgs.legacyPackages.${system};
          src = self;
          desktopInstall = desktop;
          installScript = import ./installer/executor/install.nix {
            pkgs = nixpkgs.legacyPackages.${system};
            current =
              (if desktop then mkDesktopTarget false else mkVmTarget system false).config.system.build.toplevel;
            recovery =
              (if desktop then mkDesktopTarget true else mkVmTarget system true).config.system.build.toplevel;
          };
          formatScript = (mkLayout system).config.system.build.format;
        };
      mkHost =
        name: system:
        nixpkgs.lib.nixosSystem {
          modules = [
            { nixpkgs.hostPlatform = system; }
            self.nixosModules.core
            self.nixosModules.capabilities
            self.nixosModules.uefi
            self.nixosModules.desktop
            self.nixosModules.profile
            home-manager.nixosModules.home-manager
            (./hosts + "/${name}")
          ];
        };
      mkInstaller = system: mkInstallerFor system false;
      mkInstallerFor =
        system: desktop:
        nixpkgs.lib.nixosSystem {
          modules = [
            self.nixosModules.installer
            {
              nixpkgs.hostPlatform = system;
              kirios.installer = {
                enable = true;
                installationProfile = if desktop then "desktop" else "console";
                toolsPackage = mkToolsFor system desktop;
                sourceLock = ./flake.lock;
                sourceTree = self.outPath;
                sourceMetadata = {
                  schemaVersion = 1;
                  developmentImage = true;
                  sourceNarHash = self.narHash;
                  lockSha256 = builtins.hashFile "sha256" ./flake.lock;
                  nixpkgsFlakeSha256 = builtins.hashFile "sha256" "${nixpkgs}/flake.nix";
                  inputs = nixpkgs.lib.mapAttrs (_: input: input.rev) {
                    inherit nixpkgs home-manager;
                    inherit (inputs) disko;
                  };
                };
              };
            }
          ];
        };
      installers = {
        installer-x86_64 = mkInstaller "x86_64-linux";
        installer-aarch64 = mkInstaller "aarch64-linux";
      };
    in
    {
      nixosModules = {
        core = import ./modules/core/common.nix;
        capabilities = import ./modules/core/capabilities.nix;
        uefi = import ./modules/core/uefi.nix;
        desktop = import ./modules/desktop;
        profile = import ./modules/profile;
        virtualMachine = import ./modules/hardware/virtual-machine.nix;
        templateStorage = import ./modules/hardware/template-storage.nix;
        vmTarget = import ./installer/profiles/vm-target.nix;
        vmLayout = import ./installer/profiles/vm-layout.nix;
        installer = import ./installer/iso;
      };

      packages = forAllSystems (
        system:
        {
          iso = (mkInstaller system).config.system.build.isoImage;
          kirictl = mkTools system;
          kirios-setup = mkTools system;
          vm-format-script = (mkLayout system).config.system.build.format;
          kirios-shell = import ./desktop/quickshell/package.nix {
            pkgs = nixpkgs.legacyPackages.${system};
          };
        }
        // nixpkgs.lib.optionalAttrs (system == "aarch64-linux") {
          # Developer media for a Parallels Desktop VM; see docs/implementation/parallels-arm.md.
          parallels-dev-iso =
            (nixpkgs.lib.nixosSystem {
              modules = [
                { nixpkgs.hostPlatform = system; }
                (import ./installer/parallels {
                  target = self.nixosConfigurations.parallels-arm.config.system.build.toplevel;
                  sourceTree = self.outPath;
                })
              ];
            }).config.system.build.isoImage;
        }
        // nixpkgs.lib.optionalAttrs (system == "x86_64-linux") {
          desktop-iso = (mkInstallerFor system true).config.system.build.isoImage;
        }
      );

      nixosConfigurations = {
        vm-install = mkVmTarget "x86_64-linux" false;
        vm-recovery = mkVmTarget "x86_64-linux" true;
        arm-vm-install = mkVmTarget "aarch64-linux" false;
        arm-vm-recovery = mkVmTarget "aarch64-linux" true;
        vm-desktop-install = mkDesktopTarget false;
        vm-desktop-recovery = mkDesktopTarget true;
        installer-desktop-x86_64 = mkInstallerFor "x86_64-linux" true;
        vm-test = mkHost "vm-test" "x86_64-linux";
        arm-vm = mkHost "arm-vm" "aarch64-linux";
        vm-desktop = (mkHost "vm-test" "x86_64-linux").extendModules {
          modules = [ { kirios.desktop.enable = true; } ];
        };
        arm-vm-desktop = (mkHost "arm-vm" "aarch64-linux").extendModules {
          modules = [ { kirios.desktop.enable = true; } ];
        };
        parallels-arm = mkHost "parallels-arm" "aarch64-linux";
        xps = mkHost "xps" "x86_64-linux";
        thinkstation = mkHost "thinkstation" "x86_64-linux";
      }
      // installers;

      formatter = forAllSystems (system: nixpkgs.legacyPackages.${system}.nixfmt);

      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              nixfmt
              statix
              deadnix
              python3
              git
              shellcheck
              shfmt
              cargo
              rustc
              rustfmt
              clippy
            ];
          };
        }
      );

      checks = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          evaluation = import ./tests/eval { inherit pkgs self; };
          installer-iso-boot = import ./tests/vm/installer-iso.nix { inherit pkgs self; };
          installer-preflight = import ./tests/vm/installer-iso.nix {
            inherit pkgs self;
            scenario = "preflight";
          };
          installer-plan = import ./tests/vm/installer-iso.nix {
            inherit pkgs self;
            scenario = "plan";
          };
          installer-install = import ./tests/vm/installer-install.nix { inherit pkgs self; };
          installer-failures = import ./tests/vm/installer-failures.nix { inherit pkgs self; };
          installer-format = import ./tests/vm/installer-iso.nix {
            inherit pkgs self;
            scenario = "format";
          };
          format =
            pkgs.runCommand "kirios-format"
              {
                nativeBuildInputs = [
                  pkgs.nixfmt
                  pkgs.cargo
                  pkgs.rustfmt
                  pkgs.shellcheck
                  pkgs.shfmt
                ];
              }
              ''
                find ${self} -name '*.nix' -type f -print0 | xargs -0 nixfmt --check
                cargo fmt --manifest-path ${self}/Cargo.toml -- --check
                shellcheck ${./tests/vm/preflight-check.sh}
                shfmt -d ${./tests/vm/preflight-check.sh}
                shellcheck ${./tests/vm/plan-check.sh}
                shfmt -d ${./tests/vm/plan-check.sh}
                shellcheck ${./tests/vm/format-check.sh}
                shfmt -d ${./tests/vm/format-check.sh}
                shellcheck ${./desktop/session/stop.sh}
                shfmt -d ${./desktop/session/stop.sh}
                shellcheck ${./desktop/session/lock.sh}
                shfmt -d ${./desktop/session/lock.sh}
                touch "$out"
              '';
          workflow =
            pkgs.runCommand "kirios-workflow-tests"
              {
                nativeBuildInputs = [
                  pkgs.python3
                  pkgs.git
                ];
              }
              ''
                cp -r ${self} source
                chmod -R u+w source
                cd source
                export HOME="$TMPDIR/home"
                mkdir -p "$HOME"
                python3 -m unittest discover -s tests/workflow -v
                touch "$out"
              '';
          install-plan-contracts =
            pkgs.runCommand "kirios-install-plan-contracts"
              {
                nativeBuildInputs = [ (pkgs.python3.withPackages (p: [ p.jsonschema ])) ];
              }
              ''
                cd ${self}
                python3 -m unittest discover -s tests/contracts -v
                touch "$out"
              '';
        }
        // nixpkgs.lib.optionalAttrs (system == "x86_64-linux") {
          installer-desktop = import ./tests/vm/installer-desktop.nix { inherit pkgs self; };
          foundation-vm = pkgs.testers.runNixOSTest (import ./tests/vm/foundation.nix { inherit self; });
          desktop-vm = pkgs.testers.runNixOSTest (import ./tests/vm/desktop.nix { inherit self; });
          desktop-login-vm = pkgs.testers.runNixOSTest (
            import ./tests/vm/desktop-login.nix { inherit self; }
          );
          desktop-shell-vm = pkgs.testers.runNixOSTest (
            import ./tests/vm/desktop-shell.nix { inherit self; }
          );
          desktop-preferences-vm = pkgs.testers.runNixOSTest (
            import ./tests/vm/desktop-preferences.nix { inherit self; }
          );
          desktop-welcome-vm = pkgs.testers.runNixOSTest (
            import ./tests/vm/desktop-welcome.nix { inherit self; }
          );
          desktop-experience-vm = pkgs.testers.runNixOSTest (
            import ./tests/vm/desktop-experience.nix { inherit self; }
          );
          profile-vm = pkgs.testers.runNixOSTest (import ./tests/vm/profile.nix { inherit self; });
          sync-vm = pkgs.testers.runNixOSTest (import ./tests/vm/sync.nix { inherit self; });
        }
      );
    };
}
