"""Independent JSON Schema/wire-format validation of the shared plan cases."""
import hashlib
import json
from pathlib import Path
import unittest

import jsonschema

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "tests/fixtures/install-plan"


def pairs(items):
    value = {}
    for key, item in items:
        if key in value:
            raise ValueError("Duplicate field")
        value[key] = item
    return value


def no_float(_):
    raise ValueError("Floating-point numbers are not a v2 wire representation")


class InstallPlanContracts(unittest.TestCase):
    def test_schema_and_wire_format_match_shared_cases(self):
        schema = json.loads((ROOT / "contracts/install-plan.schema.json").read_text())
        jsonschema.Draft202012Validator.check_schema(schema)
        validator = jsonschema.Draft202012Validator(schema)
        cases = json.loads((FIXTURES / "cases.json").read_text())
        self.assertGreaterEqual(len(cases), 30)
        for case in cases:
            with self.subTest(case=case["file"]):
                try:
                    value = json.loads((FIXTURES / case["file"]).read_text(),
                                       object_pairs_hook=pairs, parse_float=no_float,
                                       parse_constant=no_float)
                    validator.validate(value)
                    valid = True
                except (ValueError, jsonschema.ValidationError):
                    valid = False
                self.assertEqual(valid, case["valid"])

    def test_frozen_plan_fingerprint_vector(self):
        plan = json.loads((FIXTURES / "valid-x86.json").read_text())
        # Field order is part of v2; do not sort keys or adopt a different JSON
        # canonicalization algorithm without a protocol version transition.
        self.assertEqual(list(plan), ["schemaVersion", "release", "target", "disk", "account", "features"])
        encoded = json.dumps(plan, separators=(",", ":"), ensure_ascii=False).encode()
        fingerprint = hashlib.sha256(b"kirios-install-plan-v2\0" + encoded).hexdigest()
        self.assertEqual(fingerprint, (FIXTURES / "valid-x86.sha256").read_text().strip())

    def test_preview_schema_is_valid_and_local(self):
        for name in ("install-plan-preview", "hardware-probe", "preflight"):
            schema = json.loads((ROOT / f"contracts/{name}.schema.json").read_text())
            jsonschema.Draft202012Validator.check_schema(schema)
            self.assertTrue(schema["$id"].startswith("urn:kirios:"))


if __name__ == "__main__":
    unittest.main()
