"""Local synthetic HTTP capacity checks. Never pass an existing corpus."""
import argparse
import collections
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from contextlib import closing
import hashlib
from http.client import HTTPConnection, HTTPException
import json
import os
from pathlib import Path
import platform
import select
import subprocess
import tempfile
from threading import Barrier, BrokenBarrierError, Event
import time
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
EXE = ROOT / 'target/release/ontodoc'
LIMIT = 128 * 1024
DEADLINE = 10

PROFILES = {'B16': (16, 2096128), 'E50': (50000, 1024)}
CYCLE = 'search read verify search related search read verify search status'.split()
CYCLES = 1020
REPEATS = 3


def capacity_verdict(samples, planned):
    if len(samples) > planned:
        raise ValueError('more offers than scheduled')
    counts = collections.Counter(k for k, _ in samples)
    times = sorted(t for k, t in samples if k == 'ok')
    n = len(times)
    p95 = times[(95*n + 99)//100 - 1] if n else None
    p99 = times[(99*n + 99)//100 - 1] if n else None
    passed = (len(samples) == planned == n + counts['busy'] and n >= 1000
              and 100 * counts['busy'] <= planned and p95 is not None and p95 <= 1
              and p99 is not None and p99 <= 2)
    return {'pass': passed, 'planned': planned, 'offered': len(samples),
            'unsent': planned - len(samples), 'counts': dict(counts), 'p95': p95, 'p99': p99,
            'non_success_s': [(k, t) for k, t in samples if k != 'ok']}


def classify(frame, rid, expected):
    if frame.get('jsonrpc') != '2.0' or type(frame.get('id')) is not int or frame['id'] != rid:
        return 'invalid'
    if 'error' in frame:
        if 'result' in frame:
            return 'invalid'
        kind = frame['error']['data']['error']
        return kind if kind in ('busy', 'cap_exceeded') else 'mcp_error'
    result = frame['result']
    block, = result['content']
    if result.get('isError', False) is not False or block['type'] != 'text':
        return 'invalid'
    # Python equality treats True, 1 and 1.0 as interchangeable, even in nested lists.
    body = encoded(json.loads(block['text']))
    if 'structuredContent' in result and encoded(result['structuredContent']) != body:
        return 'invalid'
    return 'ok' if body == encoded(expected) else 'invalid'


def encoded(data):
    return json.dumps(data, sort_keys=True, separators=(',', ':')).encode()


def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def cli(root, *args):
    raw = subprocess.check_output([EXE, '--root', root, *args], timeout=120,
                                  stderr=subprocess.PIPE)
    assert len(raw) <= LIMIT
    return json.loads(raw)


def fixture(root, count, size):
    root.mkdir()
    prefix = b'# Capacity\n\ncapacityneedle synthetic paragraph.\n\n'
    line = b'capacityneedle fixed short paragraph for synthetic capacity.\n\n'
    data = (prefix + line * (size // len(line) + 1))[:size - 1] + b'\n'
    inventory = hashlib.sha256()
    for i in range(count):
        name = (f'd{i // 1000:03d}/' if count >= 1000 else '') + f'f{i:06d}.md'
        path = root / name
        path.parent.mkdir(exist_ok=True)
        with path.open('xb') as f:
            f.write(data)
        assert path.read_bytes() == data
        inventory.update(encoded([name, size, hashlib.sha256(data).hexdigest()]))
    return inventory.hexdigest()


def frame(rid, tool, args):
    return encoded({'jsonrpc': '2.0', 'id': rid, 'method': 'tools/call',
                    'params': {'name': tool, 'arguments': args}})


def prepare(root, count, size):
    inventory = fixture(root, count, size)
    cli(root, 'index')
    status = cli(root, 'status')
    assert status['fresh'] and status['documents'] == count and not status['skipped_count']
    gid = status['generation_id']
    folder = root / '.ontodoc/generations' / gid
    chunk = ('d000/' if count >= 1000 else '') + 'f000000.md#capacity~0'
    read = cli(root, 'read', chunk)
    citation = read['citation']
    assert read['id'] == chunk and read['fresh'] and 'capacityneedle' in read['text']
    query = 'capacityneedle'
    cases = {
        'status': ({}, status), 'read': ({'id': chunk}, read),
        'related': ({'chunk_id': chunk}, cli(root, 'related', chunk)),
        'search': ({'query': query}, cli(root, 'search', query)),
        'verify': ({'citations': [citation]}, cli(root, 'verify', json.dumps(citation))),
    }
    assert cases['verify'][1]['results'][0]['state'] == 'valid'
    assert cases['search'][1]['results']
    for name, (_, body) in cases.items():
        if name != 'verify':
            assert body['generation_id'] == gid and body['fresh']
    manifest = {'source': inventory, 'root_bytes': len(os.fsencode(root)), 'generation': gid,
                'artifacts': {p.name: digest(p) for p in sorted(folder.iterdir())},
                'cases': hashlib.sha256(encoded(cases)).hexdigest(),
                'body_bytes': {k: len(frame(10000, k, v[0])) for k, v in cases.items()}}
    return cases, manifest


@contextmanager
def listener(share, stats):
    process = subprocess.Popen([EXE, 'serve-http', '--docs-share', share,
                                '--listen', '127.0.0.1:0'], stdin=subprocess.DEVNULL,
                               stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, bufsize=0)
    assert process.stderr is not None
    try:
        paths = {}
        for _ in share.iterdir():
            assert select.select([process.stderr], [], [], DEADLINE)[0]
            url = urlsplit(json.loads(process.stderr.readline(4096))['endpoint'])
            assert url.hostname == '127.0.0.1' and url.port and url.scheme == 'http'
            paths[url.path] = url.port
        assert set(paths) == {f'/{p.name}/mcp' for p in share.iterdir()}
        assert len(set(paths.values())) == 1
        yield next(iter(paths.values()))
    finally:
        process.terminate()
        try:
            pid, status, usage = os.wait4(process.pid, os.WNOHANG)
            until = time.monotonic() + 15
            while not pid and time.monotonic() < until:
                time.sleep(.02)
                pid, status, usage = os.wait4(process.pid, os.WNOHANG)
            if not pid:
                process.kill()
                _, status, usage = os.wait4(process.pid, 0)
            process.returncode = os.waitstatus_to_exitcode(status)
            stats['peak_kib'] = usage.ru_maxrss
            stats['exit'] = process.returncode
        finally:
            process.stderr.close()


def offer(conn, profile, rid, name, case):
    args, expected = case
    payload = frame(rid, name, args)
    assert len(payload) <= LIMIT
    start = time.monotonic()
    try:
        conn.request('POST', f'/{profile}/mcp', payload, {
            'Content-Type': 'application/json', 'Accept': 'application/json, text/event-stream'})
        response = conn.getresponse()
        data = response.read(LIMIT + 1)
        elapsed = time.monotonic() - start
        if response.status != 200:
            state = f'http_{response.status}'
        elif len(data) > LIMIT:
            state = 'oversized'
        else:
            state = classify(json.loads(data), rid, expected)
        return ('timeout' if elapsed > DEADLINE else state, elapsed)
    except TimeoutError:
        state = 'timeout'
    except (HTTPException, OSError):
        state = 'transport'
    except (ValueError, KeyError, TypeError, AttributeError):
        state = 'invalid'
    return state, time.monotonic() - start


def run_profile(port, profile, cases, barrier, stop, cycles, log=None):
    samples = {name: [] for name in cases}
    cold = ('unsent', 0.)
    started = None
    with closing(HTTPConnection('127.0.0.1', port, timeout=DEADLINE)) as conn:
        try:
            barrier.wait(timeout=30)
            cold = offer(conn, profile, 99999, 'status', cases['status'])
            if cold[0] != 'ok':
                stop.set()
                barrier.abort()
            for cycle in range(cycles):
                barrier.wait(timeout=150)
                if started is None:
                    started = time.monotonic()
                block = []
                for i, name in enumerate(CYCLE):
                    if stop.is_set():
                        break
                    rid = 10000 + cycle * len(CYCLE) + i
                    result = offer(conn, profile, rid, name, cases[name])
                    samples[name].append(result)
                    block.append(result)
                    if result[0] not in ('ok', 'busy'):
                        stop.set()
                        barrier.abort()
                if log:
                    print(encoded([cycle, block]).decode(), file=log, flush=True)
                if stop.is_set():
                    break
        except BrokenBarrierError:
            stop.set()
    return {'cold': cold, 'elapsed': time.monotonic() - started if started else 0,
            'warm': {k: capacity_verdict(v, CYCLE.count(k) * cycles) for k, v in samples.items()}}


def run_repeat(port, cases, directory, repeat, cycles, stop):
    barrier = Barrier(len(cases))

    def worker(p):
        with (directory / f'{repeat}-{p}.jsonl').open('x') as log:
            return run_profile(port, p, cases[p], barrier, stop, cycles, log)

    with ThreadPoolExecutor(max_workers=len(cases)) as pool:
        return dict(zip(cases, pool.map(worker, cases)))


def capacity_totals(repeats, *, smoke=False):
    counts = collections.Counter()
    planned = len(CYCLE) * len(PROFILES) * (1 if smoke else CYCLES * REPEATS)
    for pair in repeats:
        for profile in pair.values():
            for row in profile['warm'].values():
                assert sum(row['counts'].values()) == row['offered']
                counts.update(row['counts'])
    assert counts.total() <= planned
    return {'planned': planned, 'offered': counts.total(), 'unsent': planned - counts.total(),
            'counts': dict(counts)}


def capacity_manifest():
    policy = (ROOT / 'src/http.rs').read_text()
    for scope, permits in [('GLOBAL', 4), ('CORPUS', 2)]:
        assert f'pub const {scope}_WORK_PERMITS: usize = {permits};' in policy
    sources = [ROOT / 'Cargo.toml', ROOT / 'Cargo.lock', *sorted((ROOT / 'src').rglob('*.rs'))]
    return {'driver': digest(Path(__file__)), 'exe': digest(EXE),
            'sources': {str(p.relative_to(ROOT)): digest(p) for p in sources},
            'host': platform.platform(), 'cpus': sorted(os.sched_getaffinity(0)),
            'rustc': subprocess.check_output(['rustc', '-V'], text=True).strip(),
            'git': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()}


def capacity_recovery(port, root, cases):
    # Force two real pointer changes, ending on the original generation.
    source = next(iter(sorted(root.glob('**/f000000.md'))))
    original = source.read_bytes()
    changed = original.replace(b'synthetic', b'different', 1)
    assert changed != original
    times = {}
    with closing(HTTPConnection('127.0.0.1', port, timeout=DEADLINE)) as conn:
        source.write_bytes(changed)
        args, _ = cases['verify']
        try:
            stale = cli(root, 'verify', json.dumps(args['citations']))
        except subprocess.CalledProcessError as error:
            if (error.returncode != 1 or error.stdout or not error.stderr
                    or json.loads(error.stderr).get('error') != 'cap_exceeded'):
                raise
            # A bounded refusal is not a stale verdict. Still check HTTP and reload.
            times['changed_cli'] = 'cap_exceeded'
            stale = None
        else:
            assert stale['results'][0]['state'] == 'stale'
            times['changed_cli'] = 'stale'
        times['changed'] = offer(conn, root.name, 50001, 'verify', (args, stale))
        start = time.monotonic()
        new = cli(root, 'index')
        times['publication'] = time.monotonic() - start
        expected = cli(root, 'status')
        assert new['generation_id'] == expected['generation_id'] != cases['status'][1]['generation_id']
        assert expected['fresh']
        times['reload'] = offer(conn, root.name, 50002, 'status', ({}, expected))
        read = cli(root, 'read', cases['read'][0]['id'])
        assert read['fresh'] and read['citation'] != cases['read'][1]['citation']
        valid = cli(root, 'verify', json.dumps(read['citation']))
        assert valid['results'][0]['state'] == 'valid'
        times['reacquired'] = offer(conn, root.name, 50003, 'verify',
                                    ({'citations': [read['citation']]}, valid))
        source.write_bytes(original)
        start = time.monotonic()
        cli(root, 'index')
        times['restore_publication'] = time.monotonic() - start
        times['restore'] = offer(conn, root.name, 50004, 'status', cases['status'])
    times['pass'] = (times['changed_cli'] == 'stale'
                     and all(times[k][0] == 'ok' for k in ('changed', 'reload', 'reacquired', 'restore'))
                     and max(times['reload'][1], times['restore'][1]) <= 5)
    return times


def capacity_run(smoke):
    directory = Path(tempfile.mkdtemp(prefix='odoc-capacity-'))
    print(directory, flush=True)
    repeats = []
    services = []
    stop = Event()
    pins = capacity_manifest()
    profiles = {'B16': (2, 1024), 'E50': (3, 2048)} if smoke else PROFILES
    with tempfile.TemporaryDirectory() as work:
        share = Path(work)
        cases, fixtures = {}, {}
        for p, shape in profiles.items():
            cases[p], fixtures[p] = prepare(share / p, *shape)
        if not smoke:
            assert fixtures['B16']['cases'] == '5551d838b28e6b8be0240285ada2ca339efa38cdeb51e75765046a67f4ea4dff'
            assert fixtures['E50']['cases'] == '318ed25106961990998612d1a185b2e14d3e6c1f9b738c30bac9737dc69ebbbc'
        (directory / 'pins.json').write_bytes(encoded({'build': pins, 'fixtures': fixtures,
                                                      'smoke': smoke}))
        for repeat in range(1 if smoke else REPEATS):
            stats = {'pass': False, 'recovery': {}}
            services.append(stats)
            try:
                with listener(share, stats) as port:
                    pair = run_repeat(port, cases, directory, repeat, 1 if smoke else CYCLES, stop)
                    repeats.append(pair)
                    if not stop.is_set():
                        for p in cases:
                            try:
                                stats['recovery'][p] = capacity_recovery(port, share/p, cases[p])
                            except Exception as error:
                                stats['recovery_error'] = type(error).__name__
                                stats['failed_profile'] = p
                                raise
                stats['pass'] = (not stop.is_set() and stats['exit'] == 0 and stats['peak_kib'] <= 2097152
                                 and all(v['pass'] for v in stats['recovery'].values())
                                 and all(v['cold'][0] == 'ok' and v['cold'][1] <= 5 for v in pair.values()))
            finally:
                summary = {'totals': capacity_totals(repeats, smoke=smoke),
                           'repeats': repeats, 'services': services}
                (directory / f'report-{repeat}.json').write_bytes(encoded(summary))
            print(repeat, summary['totals'], stats, flush=True)
            if stop.is_set():
                break
            assert pins == capacity_manifest(), 'build or source drift'
    passed = all(s['pass'] for s in services) and all(
        row['pass'] for pair in repeats for v in pair.values() for row in v['warm'].values())
    if smoke:
        return int(stop.is_set() or not all(s['pass'] for s in services))
    return int(not passed or len(repeats) != REPEATS)


if __name__ == '__main__':
    if not __debug__:
        raise SystemExit('assertions required')
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--run', action='store_true', help='full synthetic run (hours)')
    mode.add_argument('--smoke', action='store_true', help='one tiny functional cycle only')
    raise SystemExit(capacity_run(parser.parse_args().smoke))
