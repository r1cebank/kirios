"""Argument and exit-status contracts for the private user-session logout helper."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).resolve().parents[2] / "desktop/session/stop.sh"
CONFLICT = "org.freedesktop.systemd1.TransactionIsDestructive"
FALLBACK = ["--user", "--no-block", "--job-mode=replace-irreversibly",
            "start", "wayland-session-shutdown.target"]


class SessionStop(unittest.TestCase):
    def run_helper(self, responses, fallback_status=0):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "responses").write_text(json.dumps(responses))
            for name in ("uwsm", "systemctl", "sleep"):
                executable = root / name
                executable.write_text("#!" + sys.executable + "\n" + '''import json, os, sys
from pathlib import Path
root = Path(os.environ["SESSION_STOP_FIXTURE"])
name = Path(sys.argv[0]).name
with (root / "calls").open("a") as log:
    log.write(json.dumps([name, *sys.argv[1:]]) + "\\n")
if name == "uwsm":
    path = root / "responses"
    responses = json.loads(path.read_text())
    status, message = responses.pop(0)
    path.write_text(json.dumps(responses))
    print(message, file=sys.stderr if status else sys.stdout)
    sys.exit(status)
if name == "systemctl":
    sys.exit(int(os.environ["FALLBACK_STATUS"]))
''')
                executable.chmod(0o700)
            env = dict(os.environ, PATH=str(root) + os.pathsep + os.environ["PATH"],
                       SESSION_STOP_FIXTURE=str(root), FALLBACK_STATUS=str(fallback_status))
            result = subprocess.run(["bash", str(SCRIPT)], env=env,
                                    capture_output=True, text=True, timeout=10)
            calls = [json.loads(line) for line in (root / "calls").read_text().splitlines()]
            return result, calls

    def test_success_does_not_request_fallback(self):
        result, calls = self.run_helper([[0, "stopped"]])
        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "stopped\n")
        self.assertEqual(calls, [["uwsm", "stop"]])

    def test_transient_conflict_retries_original_operation(self):
        result, calls = self.run_helper([[1, CONFLICT], [0, "stopped"]])
        self.assertEqual(result.returncode, 0)
        self.assertEqual(calls, [["uwsm", "stop"], ["sleep", "1"], ["uwsm", "stop"]])

    def test_unknown_failure_preserves_status(self):
        result, calls = self.run_helper([[23, "unrelated failure"]])
        self.assertEqual(result.returncode, 23)
        self.assertIn("unrelated failure", result.stderr)
        self.assertEqual(calls, [["uwsm", "stop"]])

    def test_exhausted_conflict_submits_only_fixed_shutdown_target(self):
        result, calls = self.run_helper([[1, CONFLICT]] * 5)
        self.assertEqual(result.returncode, 0)
        self.assertEqual(calls, [["uwsm", "stop"], ["sleep", "1"]] * 5
                         + [["systemctl", *FALLBACK]])
        self.assertIn("cancelling blocked startup", result.stderr)

    def test_shutdown_submission_failure_is_preserved(self):
        result, calls = self.run_helper([[1, CONFLICT]] * 5, fallback_status=53)
        self.assertEqual(result.returncode, 53)
        self.assertEqual(calls[-1], ["systemctl", *FALLBACK])


if __name__ == "__main__":
    unittest.main()
