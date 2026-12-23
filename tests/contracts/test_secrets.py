"""The secrets schema has no place for a decrypted value (ADR 0030)."""
import copy
import json
from pathlib import Path
import unittest

import jsonschema

ROOT = Path(__file__).resolve().parents[2]


class SecretsContracts(unittest.TestCase):
    def setUp(self):
        self.schema = json.loads((ROOT / 'contracts/secrets.schema.json').read_text())
        jsonschema.Draft202012Validator.check_schema(self.schema)

    def refuses(self, name, good, changes):
        validator = jsonschema.Draft202012Validator({**self.schema, '$ref': f'#/$defs/{name}'})
        validator.validate(good)
        for change in [*changes, lambda d: d.update(value='x')]:
            bad = copy.deepcopy(good)
            change(bad)
            self.assertFalse(validator.is_valid(bad), bad)

    def test_shapes(self):
        self.refuses('status', {
            'key': 'ready', 'directory': '/run/user/1000/kirios/secrets', 'extra': [],
            'secrets': [{'name': 'token', 'layer': 'private', 'state': 'locked'}],
        }, [
            lambda d: d['secrets'][0].update(value='x'),
            lambda d: d['secrets'][0].update(name='../token'),
            lambda d: d.update(key='AGE'),
        ])
        self.refuses('unlock', {
            'changed': True, 'directory': '/run/user/1000/kirios/secrets', 'unlocked': ['token'], 'failed': []},
            [lambda d: d.update(directory='relative')])
        self.refuses('lock', {'changed': False}, [])
        self.refuses('keygen', {'path': '/home/me/key', 'recipient': 'age1' + 'q' * 58, 'protected': False},
                     [lambda d: d.update(recipient='age1plugin1x')])
        self.refuses('encrypt', {'path': 'token.age', 'recipients': 1}, [lambda d: d.update(recipients=0)])


if __name__ == '__main__':
    unittest.main()
