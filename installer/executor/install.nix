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
    findutils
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
        # Bound workers and batch size; every closure path must verify before
        # review. Any child failure makes xargs/stage fail before credentials.
        xargs -r -n 64 -P 4 nix-store --verify-path < ${closure}/store-paths
        exit 0
        ;;
      install) test "$#" = 1 ;;
      *) exit 2 ;;
    esac
    umask 077
    persist=0
    filesystems=null
    journal() {
      # Fixed call-site stages only. No command output, account input or shell
      # diagnostics enter the export. The executor owns the root-only stream.
      local stage=$1 sequence
      test -f "$runtime/install-journal.jsonl"
      test ! -L "$runtime/install-journal.jsonl"
      test "$(stat -c '%U:%a:%h' "$runtime/install-journal.jsonl")" = root:600:1
      test "$(stat -c %s "$runtime/install-journal.jsonl")" -lt 60000
      sequence=$(jq -es 'if length < 256 then length + 1 else error("journal bound") end' "$runtime/install-journal.jsonl")
      jq -cn --arg stage "$stage" --argjson sequence "$sequence" --argjson filesystems "$filesystems" \
        '{schemaVersion:1,sequence:$sequence,stage:$stage} + (if $filesystems == null then {} else {filesystems:$filesystems} end)' \
        >> "$runtime/install-journal.jsonl"
      sync "$runtime/install-journal.jsonl"
      if test "$persist" = 1 && mountpoint -q "$root"; then
        mkdir -p "$root/var/lib/kirios"
        test ! -e "$root/var/lib/kirios/install-journal.jsonl.tmp"
        test ! -L "$root/var/lib/kirios/install-journal.jsonl.tmp"
        install -m 0600 "$runtime/install-journal.jsonl" "$root/var/lib/kirios/install-journal.jsonl.tmp"
        sync "$root/var/lib/kirios/install-journal.jsonl.tmp"
        mv -T "$root/var/lib/kirios/install-journal.jsonl.tmp" "$root/var/lib/kirios/install-journal.jsonl"
        # Persist newly created ancestors as well as the atomic file replacement.
        sync "$root/var/lib/kirios" "$root/var/lib" "$root/var" "$root"
        # A no-log-replay rescue mount cannot see changes held only in Btrfs's
        # fsync tree log. Commit the containing filesystem before notification.
        sync -f "$root"
        printf 'KiriOS durable checkpoint: %s\n' "$stage"
      fi
    }
    test ! -e "$root"
    mkdir -m 0755 "$root"
    cleanup() {
      local status=$? cleanup_failed=0
      trap - EXIT
      if test "$status" != 0; then
        journal installation-failed || status=1
      fi
      for point in boot nix home .; do
        if mountpoint -q "$root/$point"; then
          umount "$root/$point" || { status=1; cleanup_failed=1; }
        fi
      done
      rmdir "$root" || { status=1; cleanup_failed=1; }
      if test "$cleanup_failed" != 0; then
        persist=0
        journal cleanup-failed || status=1
      fi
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
    filesystems=$(jq -cn --arg esp "$(blkid -s UUID -o value "$disk-part1")" --arg root "$(blkid -s UUID -o value "$disk-part2")" \
      '{espUuid:$esp,rootUuid:$root}')
    persist=1
    journal mounts-verified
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
    journal recovery-install-started
    nixos-install --root "$root" --system "$recovery" --no-root-passwd --no-channel-copy --option substituters "" </dev/null
    journal recovery-installed
    journal current-install-started
    nixos-install --root "$root" --system "$current" --no-root-passwd --no-channel-copy --option substituters "" </dev/null
    journal current-installed
    test "$(readlink "$root/nix/var/nix/profiles/system-1-link")" = "$recovery"
    test "$(readlink "$root/nix/var/nix/profiles/system-2-link")" = "$current"
    test -s "$root/boot/EFI/BOOT/BOOT${pkgs.lib.toUpper pkgs.stdenv.hostPlatform.efiArch}.EFI"
    test -s "$root/boot/limine/limine.conf"
    grep -q 'kirios-initial-recovery' "$root/boot/limine/limine.conf"
    grep -q 'kirios-installed' "$root/boot/limine/limine.conf"
    # Protected stdin is consumed only here. Suppress utility diagnostics as well;
    # the executor reports a fixed error. Neither password nor hash is a Nix value.
    journal credentials-started
    chpasswd --root "$root" --crypt-method SHA512 >/dev/null 2>&1
    journal credentials-installed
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
    journal installation-verified
    sync
    echo 'Pinned VM system, runtime account and Limine installed and verified.'
  '';
}
