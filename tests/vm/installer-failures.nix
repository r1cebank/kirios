{ pkgs, self }:
pkgs.runCommand "kirios-installer-iso-failures"
  {
    nativeBuildInputs = [ pkgs.python3 ];
    requiredSystemFeatures = [ "kvm" ];
  }
  ''
    for scenario in failed-install power-cut; do
      python3 ${./install-iso.py} \
        --scenario "$scenario" \
        --iso ${self.packages.x86_64-linux.iso}/iso/kirios-installer-x86_64.iso \
        --qemu ${pkgs.qemu_test}/bin/qemu-system-x86_64 \
        --firmware ${pkgs.OVMF.firmware} \
        --variables ${pkgs.OVMF.variables} \
        --mkfs ${pkgs.e2fsprogs}/bin/mkfs.ext4 \
        --output "$out/$scenario"
    done
  ''
