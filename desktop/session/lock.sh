#!/usr/bin/env bash
set -euo pipefail

# One lock entry point for logind, idle and suspend (ADR 0024).
# The marker lets a restarted shell take a held lock back. It is written before
# the shell is asked, so a shell that dies right after locking still restores.
marker="${XDG_RUNTIME_DIR:?}/kirios-session-locked"
if pidof hyprlock >/dev/null; then
	exit 0
fi
printf 'locked\n' >"$marker"
if [ "$(quickshell --config kirios ipc call lock engage 2>/dev/null || true)" = "true" ]; then
	exit 0
fi
# Classic experience, or no shell to answer: the accepted locker draws.
rm -f "$marker"
exec hyprlock
