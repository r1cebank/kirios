{ pkgs, self }:
let
  system = pkgs.stdenv.hostPlatform.system;
  arch = pkgs.stdenv.hostPlatform.uname.processor;
in
pkgs.runCommand "kirios-installer-iso-failures"
  {
    nativeBuildInputs = [ pkgs.python3 ];
    requiredSystemFeatures = [ "kvm" ];
  }
  ''
    for scenario in failed-install power-cut; do
      python3 ${./.}/install-iso.py \
        --scenario "$scenario" \
        --system ${system} \
        --iso ${self.packages.${system}.iso}/iso/kirios-installer-${arch}.iso \
        --qemu ${pkgs.qemu_test}/bin/qemu-system-${arch} \
        --firmware ${pkgs.OVMF.firmware} \
        --variables ${pkgs.OVMF.variables} \
        --mkfs ${pkgs.e2fsprogs}/bin/mkfs.ext4 \
        --output "$out/$scenario"
    done
  ''
