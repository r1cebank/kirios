{
  pkgs,
  current,
  recovery,
}:
let
  closure = pkgs.closureInfo {
    rootPaths = [
      current
      recovery
    ];
  };
in
pkgs.writeShellApplication {
  name = "kirios-install-fixed-vm";
  runtimeInputs = with pkgs; [
    coreutils
    util-linux
    btrfs-progs
    nix
    nixos-install
    shadow
    jq
  ];
  text = ''
    # Internal fixed stages only; never takes target, source or credential arguments.
    runtime=/run/kirios-installer
    root=/mnt/kirios-target
    disk=/dev/disk/by-id/scsi-0QEMU_QEMU_HARDDISK_KIRIOS_TARGET_01
    current=${current}
    recovery=${recovery}
    case "''${1-}" in
      prepare)
        test "$#" = 1
        # Verify every prebuilt closure object before obtaining destructive consent.
        xargs -r nix-store --verify-path < ${closure}/store-paths
        exit 0
        ;;
      install) test "$#" = 1 ;;
      *) exit 2 ;;
    esac
    umask 077
    test ! -e "$root"
    mkdir -m 0755 "$root"
    cleanup() {
      local status=$?
      trap - EXIT
      for point in boot nix home .; do
        if mountpoint -q "$root/$point"; then
          umount "$root/$point" || status=1
        fi
      done
      rmdir "$root" || status=1
      exit "$status"
    }
    trap cleanup EXIT
    mount -t btrfs -o subvol=@root "$disk-part2" "$root"
    chmod 0755 "$root"
    mkdir -m 0755 "$root/home" "$root/nix" "$root/boot"
    mount -t btrfs -o subvol=@home "$disk-part2" "$root/home"
    mount -t btrfs -o subvol=@nix "$disk-part2" "$root/nix"
    mount -t vfat -o umask=0077 "$disk-part1" "$root/boot"
    test "$(findmnt -n -o FSTYPE --target "$root")" = btrfs
    test "$(findmnt -n -o FSROOT --target "$root")" = /@root
    test "$(findmnt -n -o FSROOT --target "$root/home")" = /@home
    test "$(findmnt -n -o FSROOT --target "$root/nix")" = /@nix
    test "$(findmnt -n -o FSTYPE --target "$root/boot")" = vfat
    mkdir -p "$root/etc/nixos" "$root/var/lib/kirios"
    # This is the verified complete ISO source, with the exact installed flake
    # configuration vm-install and fixed hardware module. No user Nix is evaluated.
    cp -R /etc/kirios/install-source/. "$root/etc/nixos/"
    chmod -R u+w,go-w "$root/etc/nixos"
    cp /etc/kirios/installer-source.json "$root/var/lib/kirios/install-source.json"
    cp "$runtime/install-plan.json" "$root/var/lib/kirios/install-plan.json"
    chmod 0644 "$root/var/lib/kirios/"*.json
    # Use the pinned upstream installer; both closures are already in the live store.
    # No channel/source fetch and no root password prompt are involved.
    nixos-install --root "$root" --system "$recovery" --no-root-passwd --no-channel-copy --option substituters "" </dev/null
    nixos-install --root "$root" --system "$current" --no-root-passwd --no-channel-copy --option substituters "" </dev/null
    test "$(readlink "$root/nix/var/nix/profiles/system-1-link")" = "$recovery"
    test "$(readlink "$root/nix/var/nix/profiles/system-2-link")" = "$current"
    test -s "$root/boot/EFI/BOOT/BOOTX64.EFI"
    test -s "$root/boot/limine/limine.conf"
    grep -q 'kirios-initial-recovery' "$root/boot/limine/limine.conf"
    grep -q 'kirios-installed' "$root/boot/limine/limine.conf"
    # Protected stdin is consumed only here. Suppress utility diagnostics as well;
    # the executor reports a fixed error. Neither password nor hash is a Nix value.
    chpasswd --root "$root" --crypt-method SHA512 >/dev/null 2>&1
    # Literal crypt format prefix, never a shell parameter.
    # shellcheck disable=SC2016
    grep -q '^kirios:\$6\$' "$root/etc/shadow"
    grep -Eq '^root:[!*]:' "$root/etc/shadow"
    test "$(stat -c %U "$root/etc/shadow")" = root
    test "$(stat -c %a "$root/etc/shadow")" = 640
    cp "$root/boot/limine/limine.conf" "$runtime/limine.conf"
    jq -n --arg current "$current" --arg recovery "$recovery" \
      --arg esp "$(blkid -s UUID -o value "$disk-part1")" \
      --arg root "$(blkid -s UUID -o value "$disk-part2")" \
      '{schemaVersion:1,currentSystem:$current,recoverySystem:$recovery,espUuid:$esp,rootUuid:$root,credentialsInStore:false,secureBootSupported:false}' \
      > "$root/var/lib/kirios/installation.json"
    cp "$root/var/lib/kirios/installation.json" "$runtime/installation.json"
    sync
    echo 'Pinned VM system, runtime account and Limine installed and verified.'
  '';
}
