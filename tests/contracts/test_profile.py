"""The profile schema, catalogue and fixtures agree (ADR 0026)."""
import copy
import hashlib
import json
from pathlib import Path
import unittest

import jsonschema

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / 'tests/fixtures/profile'


def load(path):
    return json.loads(Path(path).read_text())


class ProfileContracts(unittest.TestCase):
    def setUp(self):
        self.schema = load(ROOT / 'contracts/profile.schema.json')
        jsonschema.Draft202012Validator.check_schema(self.schema)
        self.catalogue = load(ROOT / 'contracts/profile-catalogue.json')

    def validator(self, name):
        return jsonschema.Draft202012Validator({**self.schema, '$ref': f'#/$defs/{name}'})

    def test_catalogue_shape(self):
        self.assertEqual(set(self.catalogue), {'schemaVersion', 'packages', 'fileRoots', 'reserved'})
        package = self.validator('package')
        path = self.validator('relativePath')
        for name, attribute in self.catalogue['packages'].items():
            package.validate(name)
            self.assertRegex(attribute, r'^[A-Za-z0-9_-]+$')
        for root in self.catalogue['fileRoots'] + self.catalogue['reserved']:
            path.validate(root.rstrip('/'))
        for root in self.catalogue['fileRoots']:
            for reserved in self.catalogue['reserved']:
                self.assertFalse(root.startswith(reserved) or reserved.startswith(root), (root, reserved))

    def test_fixture_sources_and_stages_match(self):
        manifest = self.validator('manifest')
        staged = self.validator('staged')
        for name in ['personal', 'updated', 'collides']:
            source = load(FIXTURES / name / 'kirios-profile.json')
            manifest.validate(source)
            stage = load(FIXTURES / 'stages' / name / 'manifest.json')
            staged.validate(stage)
            self.assertEqual(stage['packages'], sorted(source['packages']))
            self.assertEqual([f['target'] for f in stage['files']], sorted(f['target'] for f in source['files']))
            for entry in source['files']:
                data = (FIXTURES / name / entry['source']).read_bytes()
                digest = hashlib.sha256(data).hexdigest()
                record = next(f for f in stage['files'] if f['target'] == entry['target'])
                self.assertEqual(record, {'target': entry['target'], 'sha256': digest, 'bytes': len(data)})
                self.assertEqual((FIXTURES / 'stages' / name / 'files' / digest).read_bytes(), data)
            for package in source['packages']:
                self.assertIn(package, self.catalogue['packages'])

    def test_manifest_rejects_unsafe_values(self):
        validator = self.validator('manifest')
        good = load(FIXTURES / 'personal/kirios-profile.json')
        for path in ['/etc/passwd', '../x', 'a/../b', 'a//b', '.git/hooks/x', 'a/.git', './a', 'a b', 'é', '']:
            for field in ['source', 'target']:
                bad = copy.deepcopy(good)
                bad['files'][0][field] = path
                self.assertFalse(validator.is_valid(bad), (field, path))
        for change in [
            lambda d: d.update(nix='import ./x.nix'),
            lambda d: d.update(schemaVersion=2),
            lambda d: d.update(name='Bad Name'),
            lambda d: d['packages'].append(d['packages'][0]),
            lambda d: d['files'][0].update(mode='0755'),
        ]:
            bad = copy.deepcopy(good)
            change(bad)
            self.assertFalse(validator.is_valid(bad))

    def test_hostile_stages_are_detectable_from_their_contents(self):
        staged = self.validator('staged')
        reserved = load(FIXTURES / 'hostile-stages/reserved-target/manifest.json')
        staged.validate(reserved)
        target = reserved['files'][0]['target']
        self.assertTrue(any(target.startswith(r) for r in self.catalogue['reserved']))
        self.assertFalse(staged.is_valid(load(FIXTURES / 'hostile-stages/extra-field/manifest.json')))
        unknown = load(FIXTURES / 'hostile-stages/unknown-package/manifest.json')
        self.assertTrue(set(unknown['packages']) - set(self.catalogue['packages']))
        tampered = load(FIXTURES / 'hostile-stages/tampered-file/manifest.json')
        record = tampered['files'][0]
        data = (FIXTURES / 'hostile-stages/tampered-file/files' / record['sha256']).read_bytes()
        self.assertNotEqual(hashlib.sha256(data).hexdigest(), record['sha256'])

    def test_report_status_and_binding_shapes(self):
        stage = load(FIXTURES / 'stages/personal/manifest.json')
        self.validator('report').validate({'valid': True, 'staged': True, 'profile': stage, 'problems': []})
        self.validator('report').validate({
            'valid': False, 'staged': False, 'profile': None,
            'problems': [{'code': 'E_PROFILE_TARGET_RESERVED', 'field': 'files', 'entry': 1}],
        })
        binding = {
            'schemaVersion': 1, 'user': 'kirios', 'name': stage['name'],
            'contentSha256': stage['contentSha256'], 'revision': stage['revision'],
            'packages': stage['packages'], 'excludedPackages': [],
            'targets': [f['target'] for f in stage['files']],
        }
        self.validator('status').validate({'bound': True, 'binding': binding})
        self.validator('status').validate({'bound': False, 'binding': None})
        self.assertFalse(self.validator('binding').is_valid({**binding, 'user': 'Root User'}))


if __name__ == '__main__':
    unittest.main()
