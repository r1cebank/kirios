{
  pkgs,
  self,
  scenario ? "rescue",
}:
let
  iso = self.packages.x86_64-linux.iso;
in
pkgs.runCommand "kirios-installer-iso-${scenario}"
  {
    nativeBuildInputs = [ (pkgs.python3.withPackages (p: [ p.jsonschema ])) ];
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
      --scenario ${scenario} \
      --mkfs ${pkgs.e2fsprogs}/bin/mkfs.ext4 \
      --preflight-script ${./preflight-check.sh} \
      --contracts ${self}/contracts \
      --output "$out"
  ''
