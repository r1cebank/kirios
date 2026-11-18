"""The published task line schema accepts written documents and rejects unsafe data."""
import copy
import json
from pathlib import Path
import unittest

import jsonschema

ROOT = Path(__file__).resolve().parents[2]
TASK = {
    'id': 't-0123456789ab',
    'title': 'Send stems',
    'due': '2026-11-17T12:00',
    'done': False,
    'created': '2026-11-17T01:02:03Z',
    'completed': None,
}


class TaskContracts(unittest.TestCase):
    def setUp(self):
        schema = json.loads((ROOT / 'contracts/tasks.schema.json').read_text())
        jsonschema.Draft202012Validator.check_schema(schema)
        self.validator = jsonschema.Draft202012Validator(schema)

    def test_header_and_task_lines_match(self):
        self.validator.validate({'schemaVersion': 1})
        self.validator.validate(TASK)
        for field, value in [('due', None), ('due', '2026-11-17'), ('done', True), ('completed', '2026-11-17T02:00:00Z')]:
            changed = copy.deepcopy(TASK)
            changed[field] = value
            self.validator.validate(changed)

    def test_unsafe_or_unknown_content_is_rejected(self):
        self.assertFalse(self.validator.is_valid({'schemaVersion': 2}))
        for field, value in [
            ('id', '../etc/passwd'), ('id', 't-XYZ'), ('title', ''), ('title', 'a\nb'), ('title', 'x' * 201),
            ('due', 'tomorrow'), ('due', '2026-13-01'), ('due', '2026-11-17T24:00'), ('done', 'true'),
            ('created', '2026-11-17 01:02:03'), ('completed', 'yes'), ('extra', 1),
        ]:
            changed = copy.deepcopy(TASK)
            changed[field] = value
            with self.subTest(field=field, value=value):
                self.assertFalse(self.validator.is_valid(changed))
        for field in TASK:
            changed = dict(TASK)
            del changed[field]
            self.assertFalse(self.validator.is_valid(changed))


if __name__ == '__main__':
    unittest.main()
