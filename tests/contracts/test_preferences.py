"""The published preference schema must accept defaults and reject unsafe data."""
import copy
import json
from pathlib import Path
import unittest

import jsonschema

ROOT = Path(__file__).resolve().parents[2]


class PreferencesContracts(unittest.TestCase):
    def test_defaults_and_all_supported_values_match_schema(self):
        schema = json.loads((ROOT / 'contracts/preferences.schema.json').read_text())
        jsonschema.Draft202012Validator.check_schema(schema)
        validator = jsonschema.Draft202012Validator(schema)
        defaults = json.loads((ROOT / 'desktop/theme/defaults.json').read_text())
        validator.validate(defaults)
        for field, property_schema in schema['properties'].items():
            for value in property_schema.get('enum', [True, False] if property_schema.get('type') == 'boolean' else []):
                changed = copy.deepcopy(defaults)
                changed[field] = value
                validator.validate(changed)
        for field, value in [('schemaVersion', 2), ('accent', '#ffffff'), ('wallpaper', '/tmp/image.svg'), ('clockVisible', 'true'), ('panelPosition', 'center'), ('experience', 'neon'), ('experience', None), ('unknown', 'ignored')]:
            changed = copy.deepcopy(defaults)
            changed[field] = value
            with self.subTest(field=field):
                self.assertFalse(validator.is_valid(changed))
        for field in defaults:
            changed = dict(defaults)
            del changed[field]
            self.assertFalse(validator.is_valid(changed))

    def test_token_foregrounds_have_readable_contrast(self):
        tokens = json.loads((ROOT / 'desktop/theme/tokens.json').read_text())

        def luminance(color):
            values = [int(color[i:i + 2], 16) / 255 for i in (1, 3, 5)]
            linear = [v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4 for v in values]
            return sum(v * w for v, w in zip(linear, (.2126, .7152, .0722)))

        for palette in [tokens, *tokens['experiences'].values()]:
            self.assertEqual(set(palette['accents']), set(tokens['accents']))
            for foreground in [palette['text'], palette['muted'], *palette['accents'].values()]:
                for background in [palette['background'], palette['panel'], palette['surface'], palette['highlight']]:
                    hi, lo = sorted([luminance(foreground), luminance(background)], reverse=True)
                    self.assertGreaterEqual((hi + .05) / (lo + .05), 4.5, (foreground, background))

        self.assertRegex(tokens['pointer'], r'^[A-Za-z0-9-]+$')
        self.assertIn(tokens['pointerSize'], (24, 32, 48, 64))

        def ratio(first, second):
            hi, lo = sorted([luminance(first), luminance(second)], reverse=True)
            return (hi + .05) / (lo + .05)

        # Terminal palettes: body text at 7:1, the seven ANSI colours and their
        # bright variants at 3:1, and a readable selection.
        for name, palette in tokens['experiences'].items():
            terminal = palette['terminal']
            self.assertGreaterEqual(ratio(terminal['foreground'], terminal['background']), 7, name)
            self.assertGreaterEqual(ratio(terminal['selectionForeground'], terminal['selectionBackground']), 4.5, name)
            self.assertEqual((len(terminal['regular']), len(terminal['bright'])), (8, 8))
            self.assertGreaterEqual(ratio(terminal['cursorText'], terminal['cursor']), 4.5, name)
            self.assertGreaterEqual(ratio(terminal['cursor'], terminal['background']), 3, name)
            self.assertRegex(palette['pointer'], r'^[A-Za-z0-9-]+$')
            for color in terminal['regular'][1:] + terminal['bright'][1:]:
                self.assertGreaterEqual(ratio(color, terminal['background']), 3, (name, color))


if __name__ == '__main__':
    unittest.main()
