{
  pkgs,
  self,
  scenario ? "rescue",
}:
let
  system = pkgs.stdenv.hostPlatform.system;
  arch = pkgs.stdenv.hostPlatform.uname.processor;
  iso = self.packages.${system}.iso;
in
assert system == "x86_64-linux" || (system == "aarch64-linux" && scenario == "rescue");
pkgs.runCommand "kirios-installer-iso-${scenario}"
  {
    nativeBuildInputs = [ (pkgs.python3.withPackages (p: [ p.jsonschema ])) ];
    requiredSystemFeatures = [ "kvm" ];
  }
  ''
    python3 ${./boot-iso.py} \
      --system ${system} \
      --iso ${iso}/iso/kirios-installer-${arch}.iso \
      --qemu ${pkgs.qemu_test}/bin/qemu-system-${arch} \
      --firmware ${pkgs.OVMF.firmware} \
      --variables ${pkgs.OVMF.variables} \
      --xorriso ${pkgs.xorriso}/bin/xorriso \
      --metadata ${
        self.nixosConfigurations."installer-${arch}".config.system.build.kiriosInstallerMetadata
      } \
      --scenario ${scenario} \
      --mkfs ${pkgs.e2fsprogs}/bin/mkfs.ext4 \
      --preflight-script ${./preflight-check.sh} \
      --contracts ${self}/contracts \
      --output "$out"
  ''
