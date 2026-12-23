"""The sync schema accepts the documented shapes and nothing looser (ADR 0028, ADR 0029)."""
import copy
import json
from pathlib import Path
import unittest

import jsonschema

ROOT = Path(__file__).resolve().parents[2]
COMMIT = 'a' * 40


class SyncContracts(unittest.TestCase):
    def setUp(self):
        self.schema = json.loads((ROOT / 'contracts/sync.schema.json').read_text())
        jsonschema.Draft202012Validator.check_schema(self.schema)

    def validator(self, name):
        return jsonschema.Draft202012Validator({**self.schema, '$ref': f'#/$defs/{name}'})

    def refuses(self, name, good, changes):
        self.validator(name).validate(good)
        for change in changes:
            bad = copy.deepcopy(good)
            change(bad)
            self.assertFalse(self.validator(name).is_valid(bad), bad)

    def test_state(self):
        self.refuses('state', {
            'schemaVersion': 1, 'url': 'git@example.org:me/profile.git', 'branch': 'main',
            'revision': COMMIT, 'fetchedAt': '2026-12-23T01:02:03Z',
        }, [
            lambda d: d.update(schemaVersion=2),
            lambda d: d.update(branch='--upload-pack=id'),
            lambda d: d.update(revision='abc1234'),
            lambda d: d.update(token='x'),
        ])

    def test_plan_and_backup(self):
        plan = {
            'host': 'desk',
            'layers': [{'layer': name, 'branch': 'main', 'revision': COMMIT,
                        'fetchedAt': '2026-12-23T01:02:03Z', 'namesHost': False}
                       for name in ['shared', 'private']],
            'valid': True, 'problems': [], 'profile': {}, 'upToDate': False,
            'packages': {'add': ['jq'], 'remove': []}, 'conflicts': 1,
            'secrets': [{'name': 'token', 'layer': 'private'}],
            'files': [{'target': '.config/helix/config.toml', 'layer': 'private', 'change': 'add',
                       'local': 'modified', 'conflict': True, 'backedUp': False}],
        }
        self.refuses('plan', plan, [
            lambda d: d['files'][0].update(local='overwritten'),
            lambda d: d['files'][0].update(target='/etc/passwd'),
            lambda d: d.pop('conflicts'),
            lambda d: d.update(host='Not A Host'),
            lambda d: d['files'][0].update(layer='public'),
            lambda d: d.update(layers=[]),
            lambda d: d['secrets'][0].update(value='x'),
        ])
        self.validator('pull').validate({
            'changed': False, 'plan': plan,
            'layers': [{'layer': 'shared', 'previousRevision': COMMIT, 'revision': COMMIT,
                        'changed': False, 'rewritten': False}]})
        self.refuses('status', {
            'configured': True, 'applied': None,
            'layers': [{'layer': 'shared', 'url': 'git@example.org:me/profile.git', 'branch': 'main',
                        'revision': COMMIT, 'fetchedAt': '2026-12-23T01:02:03Z'}],
        }, [
            lambda d: d['layers'][0].update(layer='other'),
            lambda d: d['layers'][0].update(password='x'),
        ])
        self.refuses('backup', {
            'revision': COMMIT, 'dryRun': False, 'changed': True, 'directory': '/home/me/x', 'blocked': [],
            'saved': [{'target': '.config/helix/config.toml', 'kind': 'file', 'sha256': 'b' * 64,
                       'bytes': 3, 'mode': '0644'}],
        }, [
            lambda d: d['saved'][0].update(kind='directory'),
            lambda d: d['saved'][0].update(mode='rw'),
            lambda d: d.update(directory='relative'),
        ])


if __name__ == '__main__':
    unittest.main()
