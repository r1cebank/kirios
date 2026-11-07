#!/usr/bin/env bash
# Root harness owns capture files; the diagnostic commands run unprivileged.
# shellcheck disable=SC2024
set -euo pipefail

sentinel=$(lsblk --json --paths --output PATH,SERIAL | jq -er '.blockdevices[] | select(.serial == "KIRIOS_SENTINEL") | .path')
mkdir -p /mnt/kirios-sentinel
mount -o ro,noload "$sentinel" /mnt/kirios-sentinel
udevadm settle
sudo -u nixos kirictl hardware probe --json >/tmp/kirios-probe.json
jq -e '.ok and (.data.installAllowed == false) and (.data.container == false)' /tmp/kirios-probe.json
jq -e '.data.disks[] | select(.serial == "KIRIOS_TARGET_01") | .eligibleForReview and (.byId | length > 0)' /tmp/kirios-probe.json
jq -e '.data.disks[] | select(.serial == "KIRIOS_SENTINEL") | (.eligibleForReview == false) and (.exclusionReasons | index("mounted-swap-or-held-device-tree") != null)' /tmp/kirios-probe.json
jq -e '[.data.disks[] | select(.kind != "disk") | .eligibleForReview] | all(. == false)' /tmp/kirios-probe.json

if [ "${KIRIOS_REQUIRE_ONLINE:-0}" = 1 ]; then
	# The network-enabled run must observe real synchronization, not service state.
	for _ in $(seq 1 30); do
		[ "$(timedatectl show --property=NTPSynchronized --value)" = yes ] && break
		sleep 3
	done
fi
set +e
sudo -u nixos kirios-setup --check --json >/tmp/kirios-preflight.json
rc=$?
set -e
test "$rc" = 0 || test "$rc" = 6
if [ "${KIRIOS_REQUIRE_ONLINE:-0}" = 1 ]; then
	test "$rc" = 0
fi
jq -e '.data.checks[] | select(.id == "sourceMetadata") | .status == "pass"' /tmp/kirios-preflight.json
jq -e '.data.installAllowed == false' /tmp/kirios-preflight.json

printf '3\n2\nq\n' | sudo -u nixos kirios-setup >/tmp/kirios-tui.txt 2>/tmp/kirios-tui-errors.txt
grep -q 'Kiri Setup' /tmp/kirios-tui.txt
grep -q 'KIRIOS_TARGET_01' /tmp/kirios-tui.txt
grep -q 'requires an interactive terminal' /tmp/kirios-tui-errors.txt
test "$(pgrep -xc kirios-setup)" -ge 1

interface=$(nmcli -t -f DEVICE,TYPE device status | awk -F: '$2 == "ethernet" {print $1; exit}')
test -n "$interface"
nmcli device disconnect "$interface"
set +e
sudo -u nixos kirios-setup --check --json >/tmp/kirios-offline.json
rc=$?
set -e
test "$rc" = 6
jq -e '(.ok == false) and (.error.code == "E_PREFLIGHT_BLOCKED") and (.data.installAllowed == false)' /tmp/kirios-offline.json
jq -e '.data.checks[] | select(.id == "network") | .status != "pass"' /tmp/kirios-offline.json

jq --slurpfile hardware /tmp/kirios-probe.json --slurpfile preflight /tmp/kirios-preflight.json --slurpfile offline /tmp/kirios-offline.json \
	'. + {hardwareProbe: $hardware[0], preflight: $preflight[0], offlinePreflight: $offline[0]}' \
	/tmp/kirios-iso-guest.json >/tmp/kirios-iso-guest-new.json
mv /tmp/kirios-iso-guest-new.json /tmp/kirios-iso-guest.json
