#!/usr/bin/env bash
set -euo pipefail

# UWSM 0.26.4 uses systemd's "fail" job mode. A portal that is still
# activating can temporarily conflict with the compositor stop transaction.
# Retry only that explicit conflict; preserve all other failures immediately.
for attempt in 1 2 3 4 5; do
	if output="$(uwsm stop 2>&1)"; then
		printf '%s\n' "$output"
		exit 0
	else
		status=$?
	fi
	printf '%s\n' "$output" >&2
	case "$output" in
	*org.freedesktop.systemd1.TransactionIsDestructive*)
		printf 'KiriOS: session services are still starting; retrying logout (%s/5).\n' "$attempt" >&2
		sleep 1
		;;
	*) exit "$status" ;;
	esac
done
printf 'KiriOS: logout is blocked by a service transaction; use the recovery console to inspect the user journal.\n' >&2
exit 1
