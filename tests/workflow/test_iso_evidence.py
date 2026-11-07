"""Regressions for failed VM checks losing their diagnostic evidence."""

import base64
import importlib.util
import json
from pathlib import Path
import unittest


SOURCE = Path(__file__).resolve().parents[1] / "vm/boot-iso.py"
SPEC = importlib.util.spec_from_file_location("kirios_iso_test", SOURCE)
iso = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(iso)


class GuestEvidence(unittest.TestCase):
    def transcript(self, code, guest):
        return (b"boot output\r\nKIRIOS_GUEST_JSON=" +
                base64.b64encode(json.dumps(guest).encode()) +
                f"\r\nKIRIOS_CHECK_EXIT={code}\r\n".encode())

    def test_failed_check_preserves_its_result(self):
        guest = {"preflight": {"ok": False, "data": {"checksPassed": False}}}
        self.assertEqual(iso.guest_result(self.transcript(1, guest)), (1, guest))
        self.assertEqual(iso.guest_result(self.transcript(0, {})), (0, {}))

    def test_incomplete_or_ambiguous_export_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "complete exit"):
            iso.guest_result(b"KIRIOS_CHECK_EXIT=1")
        with self.assertRaisesRegex(ValueError, "exactly one"):
            iso.guest_result(b"KIRIOS_CHECK_EXIT=1\r\n")
        with self.assertRaisesRegex(ValueError, "exactly one"):
            iso.guest_result(self.transcript(0, {}) * 2)


if __name__ == "__main__":
    unittest.main()
