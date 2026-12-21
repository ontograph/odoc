"""Synthetic client checks. Build with CARGO_BUILD_JOBS=4 cargo build --locked first."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest


BINARY = Path(__file__).resolve().parents[1] / 'target/debug/ontodoc'


class ClientEvidence(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.file = self.root / 'a.md'

    def cli(self, *args):
        raw = subprocess.check_output([BINARY, '--root', self.root, *args], timeout=10)
        self.assertLessEqual(len(raw), 128 * 1024)
        return json.loads(raw)

    def evidence(self, chunk, phrase):
        # Fixture oracle for literal phrases, not a semantic entailment test.
        read = self.cli('read', chunk)
        result = self.cli('verify', json.dumps(read['citation']))['results'][0]
        self.assertEqual(result['citation'], read['citation'])
        visible = phrase in read['text']
        supported = visible and result['state'] == 'valid' and not read['stale']
        return read, result, 'visible' if supported else 'insufficient'

    def test_evidence_contract(self):
        root = BINARY.parents[2]
        self.assertIn('docs/CLIENT_EVIDENCE.md', (root / 'README.md').read_text())
        guide = (root / 'docs/CLIENT_EVIDENCE.md').read_text()
        for marker in ('generation_unavailable', 'unmatched_terms', 'full scans',
                       'insufficient evidence', 'conflict', 'retry'):
            self.assertIn(marker, guide)

    def test_conflict_and_generation(self):
        other = self.root / 'b.md'
        self.file.write_text('# Policy\n\nV1: enable the interlock.\n')
        other.write_text('# Policy\n\nV1: disable the interlock.\n')
        self.cli('index')
        hits = self.cli('search', 'interlock')['results']
        self.assertEqual(len(hits), 2)
        reads = [self.cli('read', h['chunk_id']) for h in hits]
        citations = [r['citation'] for r in reads]
        self.assertEqual(citations, [h['citation'] for h in hits])
        self.assertEqual({c['path'] for c in citations}, {'a.md', 'b.md'})
        for read, cite in zip(reads, citations):
            self.assertFalse(read['stale'] or read['truncated'])
            source = (self.root / cite['path']).read_bytes()
            self.assertEqual(read['text'].encode(), source[cite['byte_start']:cite['byte_end']])
            action = 'enable' if cite['path'] == 'a.md' else 'disable'
            self.assertIn(f'V1: {action} the interlock.', read['text'])
        verdicts = self.cli('verify', json.dumps(citations))['results']
        self.assertEqual([v['citation'] for v in verdicts], citations)
        self.assertEqual([v['state'] for v in verdicts], ['valid', 'valid'])

        other.write_text('# Policy\n\nV2: disable the interlock.\n')
        self.cli('index')
        current = [self.cli('read', r['id']) for r in reads]
        fresh = [r['citation'] for r in current]
        self.assertNotEqual(fresh[0]['generation_id'], citations[0]['generation_id'])
        mixed = json.dumps([fresh[0], citations[1]])
        refusal = subprocess.run([BINARY, '--root', self.root, 'verify', mixed],
                                 capture_output=True, timeout=10)
        self.assertEqual(refusal.returncode, 1)
        self.assertEqual(refusal.stdout, b'')
        self.assertEqual(json.loads(refusal.stderr)['error'], 'generation_unavailable')
        batch = self.cli('verify', json.dumps(fresh))
        self.assertFalse(batch['truncated'])
        self.assertEqual([v['citation'] for v in batch['results']], fresh)
        self.assertEqual([v['state'] for v in batch['results']], ['valid', 'valid'])
        for r in current:
            version = 'V1:' if r['citation']['path'] == 'a.md' else 'V2:'
            self.assertIn(version, r['text'])

    def test_stale_erratum(self):
        claim = 'Enable the interlock.'
        text = f'# Policy\n\n{claim}\n\n## Notes\n\nOther text.\n'
        self.file.write_text(text)
        self.cli('index')
        chunk = self.cli('search', 'interlock')['results'][0]['chunk_id']
        self.file.write_text(text + '\n## Erratum\n\nThe instruction is withdrawn.\n')
        read, result, verdict = self.evidence(chunk, claim)
        self.assertIn(claim, read['text'])
        self.assertTrue(read['stale'])
        self.assertEqual(self.cli('status')['modified'], ['a.md'])
        self.assertEqual(result['state'], 'valid')
        self.assertEqual(verdict, 'insufficient')

    def test_scoped_miss(self):
        self.file.write_text('# Policy\n\nInterlock.\n')
        (self.root / 'b.md').write_text('# Colour\n\nsaffron\n')
        self.cli('index')
        for args, reason in [(('--scope', 'a.md'), None),
                             (('--scope', 'a.md', '--threshold', '0'), 'no_lexical_match'),
                             (('--scope', 'missing/', '--threshold', '0'), 'scope_empty')]:
            reply = self.cli('search', 'saffron', *args)
            self.assertEqual(reply['results'], [])
            self.assertEqual(reply['unmatched_terms'], [])
            self.assertEqual(reply['abstained'], reason)

    def test_late_match_in_indivisible_blocks(self):
        for block in ['{}', '```text\n{}\n```', '| column |\n| --- |\n| {} |']:
            with self.subTest(block=block):
                content = block.format('plain ' * 11200 + 'lateproof')
                self.file.write_text('# Note\n\n' + content + '\n')
                self.cli('index')
                hit, = self.cli('search', 'lateproof')['results']
                self.assertIsNone(hit['tier'])
                self.assertNotIn('lateproof', hit['text'])
                read, result, verdict = self.evidence(hit['chunk_id'], 'lateproof')
                self.assertTrue(read['truncated'])
                self.assertEqual(len(read['text'].encode()), 65536)
                self.assertEqual(result['state'], 'valid')
                self.assertEqual(verdict, 'insufficient')

    def test_default_chunks_and_section_projection(self):
        self.file.write_text('# Alpha\n\n' + ('needle ' * 150 + '\n\n') * 12)
        (self.root / 'b.md').write_text('# Beta\n\nneedle ' + 'plain ' * 150 + '\n')
        self.cli('index')
        # Two searches and one batch verification; cli enforces 128 KiB per reply.
        first = self.cli('search', 'needle')['results']
        fetched = self.cli('search', 'needle', '--top-k', '50')['results']
        self.assertEqual(len(fetched), 13)
        self.assertEqual(first, fetched[:10])
        sections = {}
        for hit in fetched:
            sections.setdefault(hit['section_id'], hit)
        projected = list(sections.values())[:10]
        self.assertEqual(list(sections), ['a.md#alpha', 'b.md#beta'])
        citations = [hit['citation'] for hit in fetched]
        results = self.cli('verify', json.dumps(citations))['results']
        self.assertEqual([r['citation'] for r in results], citations)
        valid = {h['chunk_id'] for h, r in zip(fetched, results) if r['state'] == 'valid'}
        for hits, expected in [(first, (10, 1, 10, 10)), (projected, (2, 2, 2, 2))]:
            distinct = {h['section_id'] for h in hits}
            visible = sum(h['tier'] == 'l2' and 'needle' in h['text'] for h in hits)
            verified = sum(h['chunk_id'] in valid for h in hits)
            self.assertEqual((len(hits), len(distinct), visible, verified), expected)

    def test_summary_is_not_a_supporting_span(self):
        claim = 'Tolerance equals seven units.'
        source = '# Plant\n\nChassis overview. ' + 'plant ' * 45 + '\n\n## Calibration\n\n' + claim + '\n'
        self.file.write_text(source)
        self.cli('index')
        hit = self.cli('search', 'plant', '--budget-bytes', '160')['results'][0]
        self.assertEqual(hit['tier'], 'l1')
        self.assertIn(claim, hit['text'])
        read, result, verdict = self.evidence(hit['chunk_id'], claim)
        self.assertEqual(read['citation'], hit['citation'])
        self.assertEqual(result['state'], 'valid')
        self.assertEqual(verdict, 'insufficient')
        child = self.cli('search', 'tolerance')['results'][0]['chunk_id']
        self.assertEqual(self.evidence(child, claim)[2], 'visible')
        self.file.write_text('note\n\n' + source)
        read, result, verdict = self.evidence(child, claim)
        self.assertTrue(read['stale'])
        self.assertEqual(result['state'], 'moved')
        self.assertEqual(result['span']['byte_start'], read['citation']['byte_start'] + 6)
        self.assertEqual(verdict, 'insufficient')


if __name__ == '__main__':
    unittest.main()
