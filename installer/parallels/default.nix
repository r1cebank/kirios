# Developer installation media for a Parallels Desktop ARM64 VM. It installs
# the prebuilt `parallels-arm` desktop offline onto the VM's one blank disk.
# This is not the product installer: it trusts a typed confirmation, a
# Parallels firmware vendor and a blank disk instead of the fixed QEMU identity.
{
  target,
  sourceTree,
}:
{
  lib,
  pkgs,
  modulesPath,
  ...
}:
let
  install = pkgs.writeShellApplication {
    name = "kirios-parallels-install";
    runtimeInputs = with pkgs; [
      coreutils
      gawk
      gnugrep
      util-linux
      gptfdisk
      dosfstools
      btrfs-progs
      systemd
      nixos-install
      nixos-enter
    ];
    text = ''
      target=${target}
      root=/mnt/kirios-target
      if test "$(id -u)" != 0; then
        echo "Run with sudo." >&2
        exit 2
      fi
      vendor=$(cat /sys/class/dmi/id/sys_vendor 2>/dev/null || true)
      case "$vendor" in
        *Parallels*) ;;
        *)
          echo "Refused: firmware vendor is '$vendor', not Parallels. This image is for a Parallels VM only." >&2
          exit 3
          ;;
      esac
      mapfile -t disks < <(lsblk -dnpo NAME,TYPE,RM,RO | awk '$2 == "disk" && $3 == 0 && $4 == 0 { print $1 }' | grep -Ev '^/dev/(loop|zram|sr)')
      if test "''${#disks[@]}" != 1; then
        echo "Refused: expected exactly one writable disk, found ''${#disks[@]}: ''${disks[*]}" >&2
        exit 3
      fi
      disk=''${disks[0]}
      if test "$(lsblk -nlo NAME "$disk" | wc -l)" != 1 || blkid -p "$disk" >/dev/null 2>&1; then
        echo "Refused: $disk is not blank (it has partitions or a signature). Use a new, empty virtual disk." >&2
        exit 3
      fi
      lsblk -dno NAME,SIZE,MODEL,SERIAL "$disk"
      echo
      echo "WARNING: this erases every byte on $disk and installs KiriOS."
      echo "Type exactly: ERASE $disk"
      read -r answer </dev/tty
      if test "$answer" != "ERASE $disk"; then
        echo "Not confirmed; nothing was written." >&2
        exit 4
      fi
      set -x
      sgdisk --zap-all "$disk"
      sgdisk -n1:0:+1G -t1:EF00 -c1:KIRIOS_ESP -n2:0:0 -t2:8300 -c2:KIRIOS_ROOT "$disk"
      udevadm settle
      mapfile -t parts < <(lsblk -nlpo NAME,TYPE "$disk" | awk '$2 == "part" { print $1 }')
      test "''${#parts[@]}" = 2
      esp=''${parts[0]}
      main=''${parts[1]}
      mkfs.vfat -F 32 -n KIRIOS_ESP "$esp"
      mkfs.btrfs -f -L KIRIOS_ROOT "$main"
      mkdir -p "$root"
      mount -t btrfs "$main" "$root"
      for sub in @root @home @nix; do btrfs subvolume create "$root/$sub"; done
      umount "$root"
      mount -t btrfs -o subvol=@root "$main" "$root"
      mkdir -p "$root/home" "$root/nix" "$root/boot"
      mount -t btrfs -o subvol=@home "$main" "$root/home"
      mount -t btrfs -o subvol=@nix "$main" "$root/nix"
      mount -t vfat -o umask=0077 "$esp" "$root/boot"
      mkdir -p "$root/etc/nixos"
      cp -R ${sourceTree}/. "$root/etc/nixos/"
      chmod -R u+w,go-w "$root/etc/nixos"
      nixos-install --root "$root" --system "$target" --no-root-passwd --no-channel-copy --option substituters "" </dev/null
      set +x
      echo
      echo "Choose the password for the kirios account."
      until nixos-enter --root "$root" -c 'passwd kirios' </dev/tty; do
        echo "Try again."
      done
      sync
      umount "$root/boot" "$root/nix" "$root/home" "$root"
      echo
      echo "KiriOS is installed. Shut down, disconnect the ISO and start the VM."
    '';
  };
in
{
  imports = [ (modulesPath + "/installer/cd-dvd/installation-cd-minimal.nix") ];
  system.nixos.distroName = "KiriOS";
  system.stateVersion = "26.05";
  networking.hostName = "kirios-parallels-live";
  services.openssh.enable = lib.mkForce false;
  boot.swraid.enable = lib.mkForce false;
  boot.loader.timeout = lib.mkForce 3;
  isoImage = {
    makeEfiBootable = true;
    makeBiosBootable = false;
    volumeID = "KIRIOS_PRL";
    storeContents = [ target ];
  };
  image.baseName = lib.mkForce "kirios-parallels-dev-aarch64";
  environment.systemPackages = [ install ];
  services.getty.helpLine = lib.mkForce ''
    KiriOS developer image for a Parallels ARM64 VM.
    Install onto the VM's blank disk: sudo kirios-parallels-install
  '';
}
