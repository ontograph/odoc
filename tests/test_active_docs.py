"""Active local references and task summaries. Set ONTODOC_TRACKED_DOCS=1 for the Git gate."""
import os
from pathlib import Path
import re
import subprocess
import unittest
from urllib.parse import unquote, urlsplit


ROOT = Path(__file__).resolve().parents[1]
BANK = ROOT / '.memory-bank'
ACTIVE = [ROOT / 'README.md', ROOT / 'docs/GAP_REMEDIATION_PLAN.md',
          BANK / 'MEMORY.md', BANK / 'project_pending-tasks.md',
          BANK / 'project_plan-current.md', BANK / 'project_architecture.md']


def tracker(name):
    # Only the repository's top-level task IDs and their own status fields.
    text = (ROOT / 'docs' / name).read_text()
    block = text.split('```yaml\nmanager_loop:\n', 1)[1].split('\n```', 1)[0]
    manager, tasks = block.split('\ntasks:\n', 1)
    ids = re.findall(r'^  ([\w.-]+):\s*$', tasks, re.M)
    statuses = re.findall(r'^    status: (\w+)$', tasks, re.M)
    if not ids or len(ids) != len(set(ids)) or len(ids) != len(statuses):
        raise ValueError(f'Unexpected tracker structure: {name}')
    return manager, dict(zip(ids, statuses))


class ActiveDocs(unittest.TestCase):
    def test_loopback_support(self):
        for path in (ROOT / 'README.md', ROOT / 'docs/DEPLOYMENT.md'):
            with self.subTest(path=path.name):
                text = path.read_text()
                self.assertIn('stdio and loopback HTTP only', text[:1000])
                self.assertIn('ontodoc --root <corpus> status', text)
                self.assertIn('before a planned restart', text.lower())

    def test_local_links(self):
        strict = os.environ.get('ONTODOC_TRACKED_DOCS') == '1'
        tracked = set()
        if strict:
            files = subprocess.check_output(['git', 'ls-files', '-z'], cwd=ROOT)
            tracked = set(files.decode().split('\0'))
        failures = []
        for doc in ACTIVE:
            for target in re.findall(r'\[[^\]]+\]\(([^)]+)\)', doc.read_text()):
                url = urlsplit(target)
                if url.scheme or not url.path:
                    continue
                path = (doc.parent / unquote(url.path)).resolve().relative_to(ROOT)
                if path.parts[0] == 'tmp' or not (ROOT / path).exists() or (strict and str(path) not in tracked):
                    failures.append((doc.name, str(path)))
        self.assertEqual(failures, [])

    def test_refactoring_count(self):
        manager, cards = tracker('REFACTORING_PLAN.md')
        self.assertIn('status: closed', manager)
        self.assertEqual(set(cards.values()), {'DONE'})
        for doc in [BANK / 'MEMORY.md', BANK / 'project_pending-tasks.md']:
            row, = [line for line in doc.read_text().splitlines() if 'REFACTORING_PLAN.md' in line]
            self.assertIn(f'{len(cards)} DONE', row)

    def test_auto_index_status(self):
        _, cards = tracker('STDIO_AUTO_INDEX_PLAN.md')
        self.assertEqual(cards['AI-1'], 'DONE')
        history = (BANK / 'ADR_ONTODOC_SERVICE.md').read_text().split('Revision 20 accepts', 1)[1]
        self.assertIn('Implemented by AI-1', history.split('Revision 19', 1)[0])

    def test_gap_selection(self):
        manager, cards = tracker('GAP_REMEDIATION_PLAN.md')
        selected, = re.findall(r'^  active_next_task: (\S+)$', manager, re.M)
        active = [key for key, state in cards.items() if state == 'ACTIVE']
        self.assertEqual(active, [] if selected == 'null' else [selected])
        self.assertLessEqual(len((BANK / 'MEMORY.md').read_text().splitlines()), 100)

    def test_gap_disposition(self):
        _, cards = tracker('GAP_REMEDIATION_PLAN.md')
        review = (ROOT / 'docs/ONTODOC_GAP_REVIEW_2026-12-19.md').read_text()
        plan = (ROOT / 'docs/GAP_REMEDIATION_PLAN.md').read_text()
        ids = re.findall(r'^### (G\d+) ', review, re.M)
        holds = re.findall(r'^\| (G\d+) \|', plan, re.M)
        self.assertTrue(ids)
        self.assertCountEqual([*cards, *holds], ids)
        done = sum(state == 'DONE' for state in cards.values())
        summary = f'{done} DONE, {len(holds)} decision holds'
        for name in ('project_plan-current.md', 'project_pending-tasks.md'):
            rows = (BANK / name).read_text().splitlines()
            row, = [line for line in rows if 'GAP_REMEDIATION_PLAN.md' in line]
            self.assertIn(summary, row)
