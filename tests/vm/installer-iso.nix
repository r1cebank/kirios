{ pkgs, self }:
let
  iso = self.packages.x86_64-linux.iso;
in
pkgs.runCommand "kirios-installer-iso-boot"
  {
    nativeBuildInputs = [ pkgs.python3 ];
    requiredSystemFeatures = [ "kvm" ];
  }
  ''
    python3 ${./boot-iso.py} \
      --iso ${iso}/iso/kirios-installer-x86_64.iso \
      --qemu ${pkgs.qemu_test}/bin/qemu-system-x86_64 \
      --firmware ${pkgs.OVMF.firmware} \
      --variables ${pkgs.OVMF.variables} \
      --xorriso ${pkgs.xorriso}/bin/xorriso \
      --metadata ${self.nixosConfigurations.installer-x86_64.config.system.build.kiriosInstallerMetadata} \
      --output "$out"
  ''
