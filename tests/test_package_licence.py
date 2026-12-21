"""Prospective standalone terms and immutable, separately licensed snapshot."""
import hashlib
import json
from pathlib import Path
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[1]
SPDX = 'AGPL-3.0-only'


class PackageLicence(unittest.TestCase):
    def test_standalone(self):
        package = tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']
        self.assertEqual(package['license'], SPDX)
        self.assertEqual(hashlib.sha256((ROOT / 'LICENSE').read_bytes()).hexdigest(),
                         '8486a10c4393cee1c25392769ddd3b2d6c242d6ec7928e1414efff7dfb2f07ef')
        readme = (ROOT / 'README.md').read_text()
        # A correct badge must not mask stale terms in the body (or vice versa).
        header, _, body = readme.partition('\n## Licence\n')
        licence, _, snapshot = body.partition('\n## Prior-Attempt Source Snapshot\n')
        self.assertIn(f'[{SPDX}](LICENSE)', header.split('\n## ', 1)[0])
        self.assertIn(f'[{SPDX}](LICENSE)', licence)
        self.assertIn('Earlier MIT releases', ' '.join(licence.split()))
        self.assertIn('separately licensed under Apache 2.0', ' '.join(snapshot.split()))
        # Target present-tense package claims, not historical or dependency grants.
        self.assertNotRegex(
            ' '.join(readme.split()),
            r'(?i)\b(?:relicensed by the root MIT licen[cs]e|'
            r'(?:root package|standalone (?:OntoDoc )?package|OntoDoc)(?: in this tree)? '
            r'is (?:licensed under (?:the )?\[?MIT|MIT-licensed))\b',
        )
        self.assertNotIn('[MIT licence](LICENSE)', readme)
        for name in ('LICENSE-APACHE', 'NOTICE', 'THIRD_PARTY_LICENSES.md'):
            self.assertIn(f'[{name}]({name})', readme)
            self.assertGreater((ROOT / name).stat().st_size, 0)
        for path in ('docs/DEPLOYMENT.md', 'CHANGELOG.md'):
            self.assertIn(SPDX, (ROOT / path).read_text())

    def test_snapshot_matches_original_manifest(self):
        manifest = (ROOT / 'COPY_MANIFEST.json').read_bytes()
        self.assertEqual(hashlib.sha256(manifest).hexdigest(),
                         'cfcead96a5ecea1fd34e22f385a44d477df5cf35c1728736c269a49684f78774')
        records = json.loads(manifest)['files']
        self.assertEqual(len({entry['path'] for entry in records}), 198)
        for entry in records:
            name = entry['path']
            with self.subTest(path=name):
                path = ROOT / ('LICENSE-APACHE' if name == 'LICENSE' else name)
                self.assertFalse(path.is_symlink())
                self.assertEqual(path.stat().st_size, entry['bytes'])
                self.assertEqual(hashlib.sha256(path.read_bytes()).hexdigest(), entry['sha256'])
