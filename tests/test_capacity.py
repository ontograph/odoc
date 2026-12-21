"""Synthetic accounting and optional local release recovery checks."""
import importlib.util
import json
import subprocess
from contextlib import closing
from http.client import HTTPConnection
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

spec = importlib.util.spec_from_file_location(
    'capacity', Path(__file__).resolve().parents[1] / 'scripts/capacity.py')
assert spec and spec.loader
capacity = importlib.util.module_from_spec(spec)
spec.loader.exec_module(capacity)


class CapacityTests(unittest.TestCase):
    @unittest.skipUnless(capacity.EXE.is_file(), 'build the release binary for recovery')
    def test_verify_work_boundary(self):
        # A refusal cannot distinguish an absent span from a unique moved span.
        # Keep the indexed citation fixed; vary only current bytes, not the driver.
        with tempfile.TemporaryDirectory() as work:
            share = Path(work)
            root = share / 'B16'
            cases, _ = capacity.prepare(root, 1, capacity.PROFILES['B16'][1])
            args, valid = cases['verify']
            citation, = args['citations']
            source = root / citation['path']
            data = source.read_bytes()
            length = citation['byte_end'] - citation['byte_start']
            self.assertEqual((citation['byte_start'], length), (0, 1163))
            # One original-offset check plus N - length + 1 candidate windows.
            # 115,406 hashes fit 128 MiB; the next exceeds it, before 1M calls.
            limit = (128 << 20) // length + length - 2
            self.assertEqual(limit, 116567)
            # Keep each relocation window distinct, even with exact reuse.
            # The moved prefix has no digits; windows crossing into the counter
            # tail differ in where the first digit appears.
            absent = b''.join(b'%08d\n' % i for i in range(limit // 9 + 1))
            moved = b'!' + data[:length] + absent
            self.assertNotIn(data[:length], absent)
            self.assertEqual(moved.find(data[:length]), 1)
            self.assertEqual(moved.rfind(data[:length]), 1)
            with capacity.listener(share, {}) as port, closing(
                    HTTPConnection('127.0.0.1', port, timeout=capacity.DEADLINE)) as conn:
                for rid, (content, state) in enumerate(((absent, 'stale'), (moved, 'moved')), 1):
                    with self.subTest(state=state):
                        source.write_bytes(content[:limit])
                        result = capacity.cli(root, 'verify', json.dumps(citation))
                        expected = {'citation': citation, 'state': state}
                        if state == 'moved':
                            expected['span'] = {'byte_start': 1, 'byte_end': length + 1,
                                                'line_start': 1, 'line_end': citation['line_end']}
                        self.assertEqual(result, {'results': [expected], 'truncated': False})
                        reply, _ = capacity.offer(conn, 'B16', rid, 'verify', (args, result))
                        self.assertEqual(reply, 'ok')

                        source.write_bytes(content[:limit + 1])
                        with self.assertRaises(subprocess.CalledProcessError) as caught:
                            capacity.cli(root, 'verify', json.dumps(citation))
                        self.assertEqual(caught.exception.returncode, 1)
                        self.assertEqual(caught.exception.stdout, b'')
                        self.assertEqual(json.loads(caught.exception.stderr)['error'], 'cap_exceeded')
                        self.assertEqual(capacity.offer(conn, 'B16', rid + 2, 'verify', (args, None))[0],
                                         'cap_exceeded')
                source.write_bytes(data)
                self.assertEqual(capacity.cli(root, 'verify', json.dumps(citation)), valid)
                self.assertEqual(capacity.offer(conn, 'B16', 5, 'verify', cases['verify'])[0], 'ok')

    @unittest.skipUnless(capacity.EXE.is_file(), 'build the release binary for recovery')
    def test_verify_mixed_batch_budget(self):
        with tempfile.TemporaryDirectory() as work:
            share = Path(work)
            root = share / 'B16'
            cases, _ = capacity.prepare(root, 2, capacity.PROFILES['B16'][1])
            changed, = cases['verify'][0]['citations']
            sibling = capacity.cli(root, 'read', 'f000001.md#capacity~0')['citation']
            length = changed['byte_end'] - changed['byte_start']
            self.assertEqual(sibling['byte_end'] - sibling['byte_start'], length)
            # Each window contains a unique complete counter at a fixed relative
            # position for its alignment. No repeated run can save SHA work.
            limit = (128 << 20) // length + length - 2
            counters = b''.join(b'%08d\n' % i for i in range(limit // 9 + 1))
            source = root / changed['path']
            stale = {'citation': changed, 'state': 'stale'}
            valid = {'citation': sibling, 'state': 'valid'}
            with capacity.listener(share, {}) as port, closing(
                    HTTPConnection('127.0.0.1', port, timeout=capacity.DEADLINE)) as conn:
                # One less window leaves room for the valid sibling's single SHA.
                source.write_bytes(counters[:limit - 1])
                pair = [sibling, changed]
                expected = {'results': [valid, stale], 'truncated': False}
                self.assertEqual(capacity.cli(root, 'verify', json.dumps(pair)), expected)
                self.assertEqual(capacity.offer(conn, 'B16', 1, 'verify',
                                                ({'citations': pair}, expected))[0], 'ok')

                source.write_bytes(counters[:limit])
                for item in (valid, stale):
                    self.assertEqual(capacity.cli(root, 'verify', json.dumps(item['citation'])),
                                     {'results': [item], 'truncated': False})
                for rid, batch in enumerate((pair, pair[::-1]), 2):
                    with self.assertRaises(subprocess.CalledProcessError) as caught:
                        capacity.cli(root, 'verify', json.dumps(batch))
                    self.assertEqual(caught.exception.returncode, 1)
                    self.assertEqual(caught.exception.stdout, b'')
                    self.assertEqual(json.loads(caught.exception.stderr)['error'], 'cap_exceeded')
                    self.assertEqual(capacity.offer(conn, 'B16', rid, 'verify',
                                                    ({'citations': batch}, None))[0], 'cap_exceeded')

    @unittest.skipUnless(capacity.EXE.is_file(), 'build the release binary for recovery')
    def test_recovery_large(self):
        with tempfile.TemporaryDirectory() as work:
            share = Path(work)
            root = share / 'B16'
            cases, _ = capacity.prepare(root, 1, capacity.PROFILES['B16'][1])
            with capacity.listener(share, {}) as port:
                result = capacity.capacity_recovery(port, root, cases)
            self.assertEqual(result['changed_cli'], 'stale')
            self.assertEqual(result['changed'][0], 'ok')
            self.assertTrue(result['pass'])
            for step in ('reload', 'reacquired', 'restore'):
                self.assertEqual(result[step][0], 'ok')
            self.assertEqual(capacity.cli(root, 'status'), cases['status'][1])

    @unittest.skipUnless(capacity.EXE.is_file(), 'build the release binary for recovery')
    def test_recovery_failure_preserves_report(self):
        with tempfile.TemporaryDirectory() as work:
            # Keep fixture creation real; redirect only the report directory.
            make = tempfile.mkdtemp
            def redirect(*args, **kwargs):
                if kwargs.get('prefix') == 'odoc-capacity-':
                    return work
                return make(*args, **kwargs)
            with patch.object(tempfile, 'mkdtemp', redirect), \
                    patch.object(capacity, 'capacity_recovery', side_effect=ValueError('bad input')):
                with self.assertRaises(ValueError):
                    capacity.capacity_run(True)
            path = Path(work) / 'report-0.json'
            self.assertTrue(path.is_file())
            report = json.loads(path.read_bytes())
            self.assertEqual(report['totals']['offered'], 20)
            service = report['services'][0]
            self.assertFalse(service['pass'])
            self.assertGreater(service['peak_kib'], 0)
            self.assertEqual(service['recovery_error'], 'ValueError')

    def test_capacity_totals_include_unsent_repeats(self):
        self.assertTrue(hasattr(capacity, 'capacity_totals'))
        row = capacity.capacity_verdict([('ok', .1), ('timeout', 11)], 4080)
        result = capacity.capacity_totals([{'B16': {'warm': {'search': row}}}])
        self.assertEqual(result, {'planned': 61200, 'offered': 2, 'unsent': 61198,
                                  'counts': {'ok': 1, 'timeout': 1}})
        self.assertEqual(capacity.capacity_totals([], smoke=True)['planned'], 20)

    def test_capacity_round_trip(self):
        self.assertTrue(hasattr(capacity, 'run_profile'))
        from threading import Barrier, Event

        cases = dict.fromkeys(capacity.CYCLE, ({}, {}))
        stop = Event()
        with patch.object(capacity, 'offer', side_effect=[('ok', .1), ('busy', .1),
                                                         ('invalid', .2)]) as send:
            data = capacity.run_profile(1, 'B16', cases, Barrier(1), stop, 1)
        self.assertTrue(stop.is_set())
        self.assertEqual(send.call_count, 3)
        self.assertEqual(data['cold'][0], 'ok')
        self.assertEqual(data['warm']['search']['counts'], {'busy': 1})
        self.assertEqual(data['warm']['read']['counts'], {'invalid': 1})
        self.assertEqual(sum(r['unsent'] for r in data['warm'].values()), 8)

    def test_capacity_thresholds(self):
        self.assertEqual(len(capacity.CYCLE) * capacity.CYCLES * len(capacity.PROFILES)
                         * capacity.REPEATS, 61200)
        samples = [('ok', 1.)] * 950 + [('ok', 2.)] * 40 + [('ok', 3.)] * 10
        row = capacity.capacity_verdict(samples + [('busy', .01)] * 10, 1010)
        self.assertTrue(row['pass'])
        self.assertEqual((row['p95'], row['p99']), (1., 2.))
        self.assertFalse(capacity.capacity_verdict(samples + [('busy', .01)] * 11, 1011)['pass'])
        self.assertFalse(capacity.capacity_verdict(samples[1:], 999)['pass'])
        self.assertFalse(capacity.capacity_verdict(samples[1:] + [('ok', 2.1)], 1000)['pass'])
        self.assertFalse(capacity.capacity_verdict(samples + [('timeout', 10.)], 1001)['pass'])
        partial = capacity.capacity_verdict(samples, 1020)
        self.assertEqual(partial['unsent'], 20)
        self.assertFalse(partial['pass'])
        with self.assertRaises(ValueError):
            capacity.capacity_verdict(samples, 999)

    def test_json_types(self):
        expected = {'fresh': True, 'rows': [{'rank': 1}, {'rank': 2}]}
        text = json.dumps({'rows': expected['rows'], 'fresh': True})
        block = {'type': 'text', 'text': text}
        result: dict = {'content': [block]}
        frame = {'id': 1, 'jsonrpc': '2.0', 'result': result}
        self.assertEqual(capacity.classify(frame, 1, expected), 'ok')
        for rid in (True, 1.0):
            with self.subTest(rid=rid):
                self.assertEqual(capacity.classify(dict(frame, id=rid), 1, expected), 'invalid')
        for flag in (0, None, ''):
            with self.subTest(flag=flag):
                reply = dict(frame, result=dict(result, isError=flag))
                self.assertEqual(capacity.classify(reply, 1, expected), 'invalid')
        result.update(isError=False, structuredContent=expected)
        self.assertEqual(capacity.classify(frame, 1, expected), 'ok')
        for rank in (True, 1.0):
            with self.subTest(rank=rank):
                altered = dict(expected, rows=[{'rank': rank}, {'rank': 2}])
                reply = dict(frame, result=dict(result, structuredContent=altered))
                self.assertEqual(capacity.classify(reply, 1, expected), 'invalid')

        # A mistyped final reply must not supply the 1000th required success.
        conn = Mock()
        response = conn.getresponse.return_value
        response.status = 200
        block['text'] = json.dumps(dict(expected, fresh=1))
        response.read.return_value = capacity.encoded(frame)
        sample = capacity.offer(conn, 'B16', 1, 'status', ({}, expected))
        self.assertFalse(capacity.capacity_verdict([('ok', .1)] * 999 + [sample], 1000)['pass'])
        self.assertEqual(sample[0], 'invalid')

    def test_refusal_is_not_success(self):
        frame: dict = {'id': 42, 'jsonrpc': '2.0', 'error': {'data': {'error': 'busy'}}}
        self.assertEqual(capacity.classify(frame, 42, {}), 'busy')
        self.assertEqual(capacity.classify(frame, 43, {}), 'invalid')
        frame['result'] = {'content': [{'type': 'text', 'text': '{}'}]}
        self.assertEqual(capacity.classify(frame, 42, {}), 'invalid')
        del frame['error']
        self.assertEqual(capacity.classify(frame, 42, {}), 'ok')
        self.assertEqual(capacity.classify(frame, 42, {'fresh': True}), 'invalid')
        frame['result']['structuredContent'] = {'other': True}
        self.assertEqual(capacity.classify(frame, 42, {}), 'invalid')
