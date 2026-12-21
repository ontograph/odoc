"""Offline 0.2.0 candidate checks; build the release binary first."""
import gzip
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest

from scripts import verify_candidate as rc


class CandidateEvidenceTests(unittest.TestCase):
    def test_cli_types(self):
        cite = {'span': {'line_start': 1}}
        replies = {
            'index': {'committed': True},
            'search': {'results': [{'chunk_id': 'a', 'citation': cite}]},
            'read': {'text': 'interlock', 'citation': cite},
            'verify': {'results': [{'state': 'valid'}]},
            'status': {'fresh': True, 'documents': 1},
            'related': {'neighbours': [{'id': 'b'}]},
        }
        cases = rc.cli_cases(lambda name, *args: replies[name])
        self.assertEqual(set(cases), set(replies) - {'index'})
        for name, key, value in [
            ('index', 'committed', 1), ('index', 'committed', 'false'),
            ('status', 'fresh', 1), ('status', 'fresh', 'false'),
            ('status', 'documents', True), ('status', 'documents', 1.0),
            ('related', 'neighbours', 'wrong'), ('read', 'text', ['interlock']),
            ('read', 'citation', {'span': {'line_start': True}}),
            ('status', 'fresh', False), ('status', 'documents', 2),
        ]:
            with self.subTest(name=name, key=key, value=value):
                changed = {**replies, name: {**replies[name], key: value}}
                reason = 'index' if name == 'index' else 'CLI evidence'
                with self.assertRaisesRegex(ValueError, reason):
                    rc.cli_cases(lambda command, *args: changed[command])

    def test_stdio_types(self):
        # A separate process exercises framing and ID checks as well as both copies.
        server = '''
import json, sys
replies = iter(json.loads(sys.argv[1]))
for line in sys.stdin:
    if 'id' in json.loads(line):
        print(json.dumps(next(replies)), flush=True)
'''
        expected = {'fresh': True, 'rows': [{'rank': 1}]}
        for field, value in [('valid', None), ('isError', False), ('structuredContent', expected),
                             ('id', True), ('id', 1.0), ('isError', 0), ('isError', None),
                             ('text', {**expected, 'fresh': 1}),
                             ('structuredContent', {**expected, 'fresh': 1}),
                             ('text', {**expected, 'rows': [{'rank': 1.0}]}),
                             ('structuredContent', {**expected, 'rows': [{'rank': True}]})]:
            with self.subTest(field=field, value=value):
                text = value if field == 'text' else dict(reversed(expected.items()))
                result = {'content': [{'type': 'text', 'text': json.dumps(text)}]}
                if field in ('isError', 'structuredContent'):
                    result[field] = value
                results = [{'serverInfo': {'version': rc.VERSION}}, {'tools': [{'name': 'status'}]}, result]
                replies = [{'jsonrpc': '2.0', 'id': i, 'result': r} for i, r in enumerate(results, 1)]
                if field == 'id':
                    replies[0]['id'] = value
                command = [sys.executable, '-B', '-c', server, json.dumps(replies)]
                cases = {'status': ({}, expected)}
                if field == 'valid' or value is False or value is expected:
                    rc.stdio(command, cases)
                else:
                    reason = 'stdio response' if field == 'id' else 'parity: status'
                    with self.assertRaisesRegex(ValueError, reason):
                        rc.stdio(command, cases)


class CandidateTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        temp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(temp.cleanup)
        cls.package = Path(temp.name) / 'candidate'
        cls.pin = rc.pack_candidate(cls.package)
        cls.archive = (cls.package / rc.ASSET).read_bytes()
        cls.receipt = (cls.package / 'validation.json').read_bytes()

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.copy = Path(temp.name)
        self.save(self.archive, self.receipt)

    def save(self, data, receipt):
        (self.copy / rc.ASSET).write_bytes(data)
        (self.copy / 'SHA256SUMS').write_text(f'{rc.sha(data)}  {rc.ASSET}\n')
        (self.copy / 'validation.json').write_bytes(receipt)

    def test_exact_repack_and_smoke(self):
        second = self.copy / 'second'
        self.assertEqual(rc.pack_candidate(second), self.pin)
        self.assertEqual((second / rc.ASSET).read_bytes(), self.archive)
        binary = rc.verify_candidate(second, self.pin)
        self.assertEqual(binary, rc.BINARY.read_bytes())
        with tarfile.open(second / rc.ASSET, 'r:gz') as archive:
            entries = archive.getmembers()
            self.assertTrue(all(m.isfile() for m in entries))
            self.assertEqual(len(entries), len(set(m.name for m in entries)))
            for name in ('LICENSE', 'LICENSE-APACHE', 'NOTICE', 'THIRD_PARTY_LICENSES.md'):
                stream = archive.extractfile('ontodoc-0.2.0/' + name)
                assert stream is not None
                self.assertEqual(stream.read(), (rc.ROOT / name).read_bytes())
        result = subprocess.run(['python3', '-B', 'scripts/verify_candidate.py', 'verify',
                                 second, '--pin', self.pin, '--smoke'], cwd=rc.ROOT,
                                capture_output=True, timeout=60)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(b'five tools; rollback OK', result.stdout)

    def test_receipt_identity(self):
        for field in ('source_base', 'packaging_base', 'source_sha256', 'packaging_sha256',
                      'version', 'binary_sha256', 'archive_sha256'):
            with self.subTest(field=field):
                receipt = json.loads(self.receipt)
                receipt[field] = '0' * len(receipt[field])
                changed = rc.encode(receipt)
                self.save(self.archive, changed)
                with self.assertRaisesRegex(ValueError, 'receipt pin'):
                    rc.verify_candidate(self.copy, self.pin)
                with self.assertRaisesRegex(ValueError, field):
                    rc.verify_candidate(self.copy, rc.sha(changed))

    def test_refuse_mixed_or_special_members_even_with_refreshed_outer_hashes(self):
        for case in ('no notice', 'old version', 'altered binary', 'link', 'duplicate', 'extra'):
            with self.subTest(case=case):
                buf = io.BytesIO()
                with tarfile.open(fileobj=io.BytesIO(self.archive), mode='r:gz') as src, \
                        tarfile.open(fileobj=buf, mode='w', format=tarfile.USTAR_FORMAT) as out:
                    for entry in src:
                        stream = src.extractfile(entry)
                        assert stream is not None
                        data = stream.read()
                        if case == 'no notice' and entry.name.endswith('/NOTICE'):
                            continue
                        if case == 'old version' and entry.name.endswith('/CHANGELOG.md'):
                            data = data.replace(b'0.2.0', b'0.1.2', 1)
                        if case == 'altered binary' and entry.name.endswith('/bin/ontodoc'):
                            data = b'!' + data[1:]
                        if case == 'link' and entry.name.endswith('/README.md'):
                            entry.type, entry.linkname, entry.size = tarfile.SYMTYPE, '../other', 0
                        out.addfile(entry, io.BytesIO(data))
                        if case == 'duplicate' and entry.name.endswith('/NOTICE'):
                            out.addfile(entry, io.BytesIO(data))
                    if case == 'extra':
                        out.addfile(tarfile.TarInfo('../other'))
                data = rc.compress(buf.getvalue())
                self.assertNotEqual(data, self.archive)
                receipt = json.loads(self.receipt)
                receipt['archive_sha256'] = rc.sha(data)
                changed = rc.encode(receipt)
                self.save(data, changed)
                reason = 'binary_sha256' if case == 'altered binary' else 'archive contents'
                with self.assertRaisesRegex(ValueError, reason):
                    rc.verify_candidate(self.copy, rc.sha(changed))

    def test_bad_checksum_and_symlink(self):
        sums = self.copy / 'SHA256SUMS'
        sums.write_bytes(sums.read_bytes() * 2)
        with self.assertRaisesRegex(ValueError, 'external checksum'):
            rc.verify_candidate(self.copy, self.pin)
        self.save(self.archive, self.receipt)
        archive = self.copy / rc.ASSET
        archive.unlink()
        archive.symlink_to(self.package / rc.ASSET)
        with self.assertRaises(OSError):
            rc.verify_candidate(self.copy, self.pin)

    def test_inflation_cap(self):
        data = gzip.compress(bytes(rc.MAX_TOTAL + 1))
        receipt = json.loads(self.receipt)
        receipt['archive_sha256'] = rc.sha(data)
        changed = rc.encode(receipt)
        self.save(data, changed)
        with self.assertRaisesRegex(ValueError, 'decompressed'):
            rc.verify_candidate(self.copy, rc.sha(changed))
