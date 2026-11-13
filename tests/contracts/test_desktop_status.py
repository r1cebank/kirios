"""Public local-observation schemas must not invent success for unknown state."""
import copy
import json
from pathlib import Path
import unittest
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[2]


class DesktopStatusContracts(unittest.TestCase):
    def test_status_example_and_explicit_unknowns(self):
        schema = json.loads((ROOT / "contracts/status.schema.json").read_text())
        Draft202012Validator.check_schema(schema)
        check = Draft202012Validator(schema)
        value = json.loads((ROOT / "contracts/kirictl-status.example.json").read_text())
        check.validate(value)
        for field, invalid in [("network", "Internet verified"), ("shell", "probably fine"), ("currentSystem", 3)]:
            broken = copy.deepcopy(value)
            broken["data"][field] = invalid
            self.assertTrue(list(check.iter_errors(broken)))
        broken = copy.deepcopy(value)
        broken["data"]["performanceMode"] = "balanced"
        self.assertTrue(list(check.iter_errors(broken)))

    def test_doctor_has_real_observations_and_no_fix_contract(self):
        schema = json.loads((ROOT / "contracts/doctor.schema.json").read_text())
        Draft202012Validator.check_schema(schema)
        value = json.loads((ROOT / "contracts/kirictl-status.example.json").read_text())
        observed = value["data"]
        value["data"] = {"healthy": False, "observed": observed, "scope": "local-observations-only", "checks": [{"id": name, "status": "warn", "message": "Unavailable"} for name in ["nixos", "network", "session", "shell", "audio", "preferences", "secure-boot"]]}
        Draft202012Validator(schema).validate(value)
        value["data"]["fixed"] = True
        self.assertTrue(list(Draft202012Validator(schema).iter_errors(value)))
