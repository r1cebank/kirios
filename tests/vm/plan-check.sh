#!/usr/bin/env bash
# Root harness captures evidence; all product commands run as the live user.
# shellcheck disable=SC2024
set -euo pipefail

case "$(jq -r .system /etc/kirios/installer-source.json)" in
x86_64-linux) fixture=valid-x86.json ;;
aarch64-linux) fixture=valid-arm.json ;;
*) exit 3 ;;
esac
jq --arg source "$(jq -r .sourceNarHash /etc/kirios/installer-source.json)" \
	'.release.sourceNarHash = $source' \
	/etc/kirios/install-source/tests/fixtures/install-plan/"$fixture" >/tmp/kirios-plan.json
cp /tmp/kirios-plan.json /tmp/kirios-plan-original.json
sudo -u nixos kirios-setup --validate-plan /tmp/kirios-plan.json --json >/tmp/kirios-plan-preview.json
jq -e '.ok and (.data.installAllowed == false) and (.data.diskObservation.selected.serial == "KIRIOS_TARGET_01")' /tmp/kirios-plan-preview.json
phrase=$(jq -r .data.confirmationPhrase /tmp/kirios-plan-preview.json)

set +e
printf '\n' | sudo -u nixos kirios-setup --review-plan /tmp/kirios-plan.json >/tmp/kirios-plan-piped.txt 2>&1
piped=$?
printf 'wrong phrase\n' | sudo -u nixos timeout 100 script --quiet --return --command 'kirios-setup --review-plan /tmp/kirios-plan.json' /dev/null >/tmp/kirios-plan-wrong.txt 2>&1
wrong=$?
printf '%s\n' "$phrase" | sudo -u nixos timeout 100 script --quiet --return --command 'kirios-setup --review-plan /tmp/kirios-plan.json' /dev/null >/tmp/kirios-plan-correct.txt 2>&1
correct=$?
set -e
test "$piped" = 7
test "$wrong" = 7
test "$correct" = 0
grep -q 'Consent checked for plan' /tmp/kirios-plan-correct.txt
grep -q 'No writes performed' /tmp/kirios-plan-correct.txt

wait_for_review() {
	for _ in $(seq 1 120); do
		grep -q 'Type the exact confirmation phrase' "$1" && return 0
		sleep 0.5
	done
	return 1
}

# Mutate a valid field after the live process displays its immutable preview.
set +e
# Poll the consumer's append-only console log to synchronize input with its prompt.
# shellcheck disable=SC2094
(
	set -e
	wait_for_review /tmp/kirios-plan-mutation.txt
	jq '.account.hostname = "changed-host"' /tmp/kirios-plan.json >/tmp/kirios-plan-new.json
	mv /tmp/kirios-plan-new.json /tmp/kirios-plan.json
	touch /tmp/kirios-plan-mutated
	printf '%s\n' "$phrase"
) | sudo -u nixos timeout 100 script --quiet --return --command 'kirios-setup --review-plan /tmp/kirios-plan.json' /dev/null >/tmp/kirios-plan-mutation.txt 2>&1
changed_plan=$?
set -e
test -f /tmp/kirios-plan-mutated
test "$changed_plan" = 7
grep -q E_CONFIRMATION_REQUIRED /tmp/kirios-plan-mutation.txt
cp /tmp/kirios-plan-original.json /tmp/kirios-plan.json

# Repoint the selected alias to the mounted sentinel only inside this VM. No
# partition/filesystem operation is performed; restore the original link.
byid=$(jq -r .disk.byIdPath /tmp/kirios-plan.json)
original=$(readlink -f "$byid")
sentinel=$(lsblk --json --paths --output PATH,SERIAL | jq -er '.blockdevices[] | select(.serial == "KIRIOS_SENTINEL") | .path')
trap 'ln -sfn "$original" "$byid"' EXIT
set +e
# Poll the consumer's append-only console log to synchronize input with its prompt.
# shellcheck disable=SC2094
(
	set -e
	wait_for_review /tmp/kirios-plan-replacement.txt
	ln -sfn "$sentinel" "$byid"
	touch /tmp/kirios-plan-replaced
	printf '%s\n' "$phrase"
) | sudo -u nixos timeout 100 script --quiet --return --command 'kirios-setup --review-plan /tmp/kirios-plan.json' /dev/null >/tmp/kirios-plan-replacement.txt 2>&1
changed_disk=$?
set -e
ln -sfn "$original" "$byid"
trap - EXIT
test -f /tmp/kirios-plan-replaced
test "$changed_disk" = 5
grep -q E_DISK_CHANGED /tmp/kirios-plan-replacement.txt

jq '.release.sourceNarHash = "sha256-BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBA="' /tmp/kirios-plan.json >/tmp/kirios-plan-untrusted.json
set +e
sudo -u nixos kirios-setup --validate-plan /tmp/kirios-plan-untrusted.json --json >/tmp/kirios-plan-source-error.json
source_error=$?
set -e
test "$source_error" = 8
jq -e '.error.code == "E_SOURCE_INVALID"' /tmp/kirios-plan-source-error.json

jq -n --argjson piped "$piped" --argjson wrong "$wrong" --argjson correct "$correct" \
	--argjson changedPlan "$changed_plan" --argjson changedDisk "$changed_disk" --argjson sourceError "$source_error" \
	'{pipedExit:$piped,wrongPhraseExit:$wrong,correctPhraseExit:$correct,changedPlanExit:$changedPlan,changedDiskExit:$changedDisk,sourceMismatchExit:$sourceError,installAllowed:false}' \
	>/tmp/kirios-plan-review.json
