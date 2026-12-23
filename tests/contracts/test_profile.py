"""The profile schema, catalogue and fixtures agree (ADR 0026, ADR 0029)."""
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

    def combined(self, sources, host):
        """What a stage must hold, worked out here rather than by kirictl."""
        packages, files = set(), {}
        for name in sources:
            source = load(FIXTURES / name / 'kirios-profile.json')
            self.validator('manifest').validate(source)
            own = [h for h in source.get('hosts', []) if h['name'] == host]
            for section in [source, *own]:
                packages.update(section.get('packages', []))
                for entry in section.get('files', []):
                    files[entry['target']] = (FIXTURES / name / entry['source']).read_bytes()
        return sorted(packages), files

    def test_fixture_sources_and_stages_match(self):
        for name, sources, host in [
            ('personal', ['personal'], None),
            ('updated', ['updated'], None),
            ('collides', ['collides'], None),
            ('shared', ['shared'], 'kirios-vm'),
            ('shared-arm', ['shared'], 'kirios-arm-vm'),
            ('layered', ['shared', 'private'], 'kirios-vm'),
        ]:
            packages, files = self.combined(sources, host)
            stage = load(FIXTURES / 'stages' / name / 'manifest.json')
            self.validator('staged').validate(stage)
            self.assertEqual(stage['name'], load(FIXTURES / sources[0] / 'kirios-profile.json')['name'])
            self.assertEqual(stage['host'], host)
            self.assertEqual(stage['privateRevision'] is not None, len(sources) == 2)
            self.assertEqual(stage['packages'], packages)
            self.assertEqual([f['target'] for f in stage['files']], sorted(files))
            for record in stage['files']:
                data = files[record['target']]
                digest = hashlib.sha256(data).hexdigest()
                self.assertEqual(record, {'target': record['target'], 'sha256': digest, 'bytes': len(data)})
                self.assertEqual((FIXTURES / 'stages' / name / 'files' / digest).read_bytes(), data)
            self.assertEqual(
                {p.name for p in (FIXTURES / 'stages' / name / 'files').iterdir()},
                {f['sha256'] for f in stage['files']})
            canonical = {key: stage[key] for key in ['schemaVersion', 'name', 'packages', 'files']}
            self.assertEqual(
                stage['contentSha256'],
                hashlib.sha256(json.dumps(canonical, separators=(',', ':')).encode()).hexdigest())
            for package in packages:
                self.assertIn(package, self.catalogue['packages'])

    def test_hosts_are_strict(self):
        validator = self.validator('manifest')
        good = load(FIXTURES / 'shared/kirios-profile.json')
        for change in [
            lambda h: h.update(name='Bad.Name'),
            lambda h: h.pop('name'),
            lambda h: h.update(command='id'),
            lambda h: h['files'][0].update(target='../x'),
            lambda h: h.update(secrets=[{'name': 'x', 'source': 'x.age', 'target': '.ssh/config'}]),
        ]:
            bad = copy.deepcopy(good)
            change(bad['hosts'][0])
            self.assertFalse(validator.is_valid(bad))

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
        self.validator('report').validate({'valid': True, 'staged': True, 'profile': stage, 'secrets': ['token'], 'problems': []})
        self.validator('report').validate({
            'valid': False, 'staged': False, 'profile': None, 'secrets': [],
            'problems': [{'code': 'E_PROFILE_TARGET_RESERVED', 'layer': None, 'host': 2, 'field': 'files', 'entry': 1}],
        })
        binding = {
            'schemaVersion': 1, 'user': 'kirios', 'name': stage['name'],
            'contentSha256': stage['contentSha256'], 'revision': stage['revision'],
            'privateRevision': None, 'host': 'kirios-vm',
            'packages': stage['packages'], 'excludedPackages': [],
            'targets': [f['target'] for f in stage['files']],
        }
        self.validator('status').validate({'bound': True, 'binding': binding})
        self.validator('status').validate({'bound': False, 'binding': None})
        self.assertFalse(self.validator('binding').is_valid({**binding, 'user': 'Root User'}))


if __name__ == '__main__':
    unittest.main()
