#!/usr/bin/env bash
# Root test harness only; product requests run through the ordinary live user.
# shellcheck disable=SC2024
set -euo pipefail

piped=-1 wrong=-1 locked=-1 replaced=-1 source_error=-1 correct=-1 retry=-1 unprivileged=-1
layout_verified=false negative_clean=false
before='' after=''
byid=/dev/disk/by-id/scsi-0QEMU_QEMU_HARDDISK_KIRIOS_TARGET_01
save_result() {
	ln -sfn /dev/sda "$byid"
	local log=/run/kirios-installer/format.log
	test -f "$log" || log=/dev/null
	local marker=/run/kirios-installer/format-attempted.json
	test -f "$marker" || marker=/tmp/kirios-format-null.json
	printf 'null\n' >/tmp/kirios-format-null.json
	test -f /tmp/kirios-vm-partitions.json || printf 'null\n' >/tmp/kirios-vm-partitions.json
	test -f /tmp/kirios-vm-subvolumes.txt || touch /tmp/kirios-vm-subvolumes.txt
	for file in /tmp/kirios-format-{piped,unprivileged,wrong,source,locked,replaced,correct,retry}.txt; do
		test ! -f "$file" || tail -n 2 "$file"
	done >/tmp/kirios-format-case-tails.txt
	jq -n --argjson piped "$piped" --argjson wrong "$wrong" --argjson locked "$locked" \
		--argjson replaced "$replaced" --argjson source "$source_error" --argjson correct "$correct" \
		--argjson retry "$retry" --argjson unprivileged "$unprivileged" \
		--argjson verified "$layout_verified" --argjson negativeClean "$negative_clean" \
		--arg before "$before" --arg after "$after" --rawfile log "$log" \
		--slurpfile marker "$marker" --slurpfile partitions /tmp/kirios-vm-partitions.json \
		--rawfile subvolumes /tmp/kirios-vm-subvolumes.txt --rawfile cases /tmp/kirios-format-case-tails.txt \
		'{pipedExit:$piped,wrongPhraseExit:$wrong,lockedExit:$locked,changedDiskExit:$replaced,sourceMismatchExit:$source,correctPhraseExit:$correct,retryExit:$retry,unprivilegedExit:$unprivileged,layoutVerified:$verified,negativeCasesNoWrites:$negativeClean,negativeTargetSha256Before:$before,negativeTargetSha256After:$after,formatLog:$log,attemptMarker:$marker[0],partitions:$partitions[0],subvolumes:($subvolumes|split("\n")|map(select(length>0))),caseOutputTail:$cases}' \
		>/tmp/kirios-vm-format.json
}
trap save_result EXIT

setup=$(readlink -f "$(command -v kirios-setup)")
helper="${setup%/bin/kirios-setup}/libexec/kirios-vm-format"
test "$(stat -c '%U:%G:%a' /run/kirios-installer)" = root:root:700
target_hash() {
	if [ "$(uname -m)" = aarch64 ]; then
		# Same complete SHA-256; bypass slow nested-VM block page-cache reads.
		dd if=/dev/sda iflag=direct bs=16M status=none | sha256sum
	else
		sha256sum /dev/sda
	fi
}
printf 'KiriOS format test: hashing initial target\n'
before=$(target_hash | awk '{print $1}')
printf 'KiriOS format test: refusal checks\n'
set +e
printf '\n' | sudo -u nixos kirios-setup --format-vm-plan /tmp/kirios-plan.json >/tmp/kirios-format-piped.txt 2>&1
piped=$?
sudo -u nixos "$helper" >/tmp/kirios-format-unprivileged.txt 2>&1
unprivileged=$?
printf 'wrong\n' | sudo -u nixos timeout 100 script --quiet --return --command 'kirios-setup --format-vm-plan /tmp/kirios-plan.json' /dev/null >/tmp/kirios-format-wrong.txt 2>&1
wrong=$?
printf '\n' | sudo -u nixos timeout 100 script --quiet --return --command 'kirios-setup --format-vm-plan /tmp/kirios-plan-untrusted.json' /dev/null >/tmp/kirios-format-source.txt 2>&1
source_error=$?
set -e
test "$piped" = 7
test "$unprivileged" = 4
test "$wrong" = 7
test "$source_error" = 8

(
	flock --exclusive 9
	touch /tmp/kirios-format-lock-held
	sleep 5
) 9>/run/kirios-installer/format.lock &
locker=$!
for _ in $(seq 1 50); do
	test -f /tmp/kirios-format-lock-held && break
	sleep 0.1
done
test -f /tmp/kirios-format-lock-held
set +e
printf '\n' | sudo -u nixos timeout 100 script --quiet --return --command 'kirios-setup --format-vm-plan /tmp/kirios-plan.json' /dev/null >/tmp/kirios-format-locked.txt 2>&1
locked=$?
set -e
wait "$locker"
test "$locked" = 11

send_review() {
	local log=$1 action=$2
	for _ in $(seq 1 120); do
		if grep -q '^VM format confirmation' "$log"; then
			if [ "$action" = replace ]; then
				ln -sfn /dev/sdb "$byid"
			fi
			sed -n 's/^Type exactly: //p' "$log" | tr -d '\r'
			return 0
		fi
		sleep 0.5
	done
	return 1
}

set +e
# Prompt synchronization intentionally polls the pipeline's growing output log.
# shellcheck disable=SC2094
send_review /tmp/kirios-format-replaced.txt replace | sudo -u nixos timeout 100 script --quiet --return --command 'kirios-setup --format-vm-plan /tmp/kirios-plan.json' /dev/null >/tmp/kirios-format-replaced.txt 2>&1
replaced=$?
set -e
ln -sfn /dev/sda "$byid"
test "$replaced" = 5
test ! -e /run/kirios-installer/format-attempted.json
printf 'KiriOS format test: hashing refused target\n'
after=$(target_hash | awk '{print $1}')
test "$before" = "$after"
negative_clean=true
printf 'KiriOS format test: confirmed formatter\n'

set +e
# Prompt synchronization intentionally polls the pipeline's growing output log.
# shellcheck disable=SC2094
send_review /tmp/kirios-format-correct.txt confirm | sudo -u nixos timeout 220 script --quiet --return --command 'kirios-setup --format-vm-plan /tmp/kirios-plan.json' /dev/null >/tmp/kirios-format-correct.txt 2>&1
correct=$?
set -e
test "$correct" = 0
grep -q 'VM layout formatted and verified' /tmp/kirios-format-correct.txt
test "$(stat -c '%U:%G:%a' /run/kirios-installer/format-attempted.json)" = root:root:600
test "$(stat -c '%U:%G:%a' /run/kirios-installer/format.log)" = root:root:600

set +e
printf '\n' | sudo -u nixos timeout 100 script --quiet --return --command 'kirios-setup --format-vm-plan /tmp/kirios-plan.json' /dev/null >/tmp/kirios-format-retry.txt 2>&1
retry=$?
set -e
test "$retry" = 11

sfdisk --json /dev/sda >/tmp/kirios-vm-partitions.json
jq -e '.partitiontable | .label == "gpt" and (.partitions | length == 2) and (.partitions[0].type == "C12A7328-F81F-11D2-BA4B-00A0C93EC93B") and (.partitions[0].size * .sectorsize == 1073741824)' /tmp/kirios-vm-partitions.json
test "$(blkid -s TYPE -o value /dev/sda1)" = vfat
test "$(blkid -s LABEL -o value /dev/sda1)" = KIRIOS_ESP
test "$(blkid -s TYPE -o value /dev/sda2)" = btrfs
test "$(blkid -s LABEL -o value /dev/sda2)" = KIRIOS_ROOT
mkdir -p /mnt/kirios-layout-check
mount -t btrfs -o ro,rescue=nologreplay,subvolid=5 /dev/sda2 /mnt/kirios-layout-check
btrfs subvolume list /mnt/kirios-layout-check | awk '{print $NF}' | sort >/tmp/kirios-vm-subvolumes.txt
test "$(cat /tmp/kirios-vm-subvolumes.txt)" = $'@home\n@nix\n@root'
umount /mnt/kirios-layout-check
layout_verified=true
