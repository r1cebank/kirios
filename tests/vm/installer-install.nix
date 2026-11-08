{ pkgs, self }:
pkgs.runCommand "kirios-installer-iso-install"
  {
    nativeBuildInputs = [ pkgs.python3 ];
    requiredSystemFeatures = [ "kvm" ];
  }
  ''
    python3 ${./install-iso.py} \
      --iso ${self.packages.x86_64-linux.iso}/iso/kirios-installer-x86_64.iso \
      --qemu ${pkgs.qemu_test}/bin/qemu-system-x86_64 \
      --firmware ${pkgs.OVMF.firmware} \
      --variables ${pkgs.OVMF.variables} \
      --mkfs ${pkgs.e2fsprogs}/bin/mkfs.ext4 \
      --output "$out"
  ''
