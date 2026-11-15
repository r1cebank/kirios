{ pkgs, self }:
pkgs.runCommand "kirios-desktop-iso-install"
  {
    nativeBuildInputs = [
      (pkgs.python3.withPackages (p: [
        p.pillow
        p.lz4
      ]))
    ];
    requiredSystemFeatures = [ "kvm" ];
  }
  ''
    python3 ${./.}/install-desktop.py \
      --iso ${self.packages.x86_64-linux.desktop-iso}/iso/kirios-desktop-installer-x86_64.iso \
      --qemu ${pkgs.qemu_test}/bin/qemu-system-x86_64 \
      --firmware ${pkgs.OVMF.firmware} \
      --variables ${pkgs.OVMF.variables} \
      --mkfs ${pkgs.e2fsprogs}/bin/mkfs.ext4 \
      --output "$out"
  ''
