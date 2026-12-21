"""Build and check the local 0.2.0 archive. See docs/RELEASE_0.2.0_PLAN.md.

Use a trusted, quiescent checkout. Verification never executes a candidate
unless --smoke is explicit and the independent receipt pin matches.
"""
import argparse
import gzip
import io
import json
import os
from pathlib import Path
import selectors
import subprocess
import tarfile
import tempfile
import time
import tomllib
import zlib

if __package__:
    from . import verify_release as limits
else:
    import verify_release as limits

read_regular = limits.read_regular
require = limits.require
sha = limits.sha
MAX_TOTAL = limits.MAX_TOTAL
ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / 'target/release/ontodoc'
VERSION = '0.2.0'
PREFIX = 'ontodoc-' + VERSION
ASSET = PREFIX + '-linux-x86_64-gnu.tar.gz'
DOCS = ('LICENSE', 'LICENSE-APACHE', 'NOTICE', 'THIRD_PARTY_LICENSES.md',
        'README.md', 'CHANGELOG.md', 'docs/DEPLOYMENT.md', 'docs/CLIENT_EVIDENCE.md')
RECIPE = ('install.sh', 'scripts/verify_candidate.py', 'scripts/verify_release.py',
          'tests/test_candidate.py', 'docs/RELEASE_0.2.0_PLAN.md')


def encode(value):
    return (json.dumps(value, sort_keys=True, separators=(',', ':')) + '\n').encode()


def inputs():
    base = limits.git(ROOT, 'rev-parse', '--verify', 'HEAD^{commit}', limit=64).decode().strip()
    sources = limits.workspace_inventory(ROOT)
    require(sources.keys() == limits.git_inventory(ROOT, base).keys(), 'source inventory')
    package = tomllib.loads(read_regular(ROOT / 'Cargo.toml', limits.MAX_RECEIPT).decode())['package']
    lock = tomllib.loads(read_regular(ROOT / 'Cargo.lock', limits.MAX_MEMBER).decode())
    require(package['name'] == 'ontodoc' and package['version'] == VERSION
            and package['license'] == 'AGPL-3.0-only' and package['publish'] is False
            and [p['version'] for p in lock['package'] if p['name'] == 'ontodoc'] == [VERSION],
            'package metadata')
    docs = {}
    result: dict[str, object] = {'version': VERSION, 'archive': ASSET, 'install_path': 'bin/ontodoc'}
    for scope, names in [('source', sorted(sources)), ('packaging', sorted(DOCS + RECIPE))]:
        hashes = {}
        remaining = MAX_TOTAL
        for name in names:
            data = read_regular(ROOT / name, min(remaining, limits.MAX_MEMBER))
            require(data, f'empty input: {name}')
            remaining -= len(data)
            hashes[name] = sha(data)
            if name in DOCS:
                docs[name] = data
        # A dirty base commit is not the identity of the candidate. A clean
        # scoped commit is recorded only when its Git bytes actually match.
        changed = limits.git(ROOT, 'status', '--porcelain=v1', '-uall', '--', *names,
                             limit=limits.MAX_RECEIPT)
        tracked = limits.git(ROOT, 'ls-tree', '-rz', '--name-only', base, '--', *names,
                             limit=limits.MAX_RECEIPT)
        clean = not changed and set(os.fsdecode(tracked).split('\0')[:-1]) == set(names)
        if clean:
            clean = all(sha(limits.git(ROOT, 'show', f'{base}:{n}')) == h for n, h in hashes.items())
        result[scope + '_base'] = base
        result[scope + '_commit'] = base if clean else None
        result[scope + '_sha256'] = sha(encode(hashes))
    require(docs['CHANGELOG.md'].startswith(b'# Changelog\n\n## 0.2.0 '), 'changelog version')
    return result, docs


def compress(data):
    buf = io.BytesIO()
    with gzip.GzipFile(filename='', fileobj=buf, mode='wb', compresslevel=6, mtime=0) as gz:
        gz.write(data)
    return buf.getvalue()


def canonical_tar(binary, docs):
    # The binary is always first. Every header, padding byte and checksum is
    # regenerated, not interpreted as an extraction instruction.
    files = {'bin/ontodoc': binary, **docs}
    files['SHA256SUMS'] = ''.join(f'{sha(files[n])}  {n}\n' for n in sorted(files)).encode()
    require(sum(map(len, files.values())) + 20480 <= MAX_TOTAL, 'archive size')
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode='w', format=tarfile.USTAR_FORMAT) as tar:
        for name, content in files.items():
            item = tarfile.TarInfo(f'{PREFIX}/{name}')
            item.size = len(content)
            item.mode = 0o755 if name == 'bin/ontodoc' else 0o644
            tar.addfile(item, io.BytesIO(content))
    return buf.getvalue()


def pack_candidate(directory):
    record, docs = inputs()
    binary = read_regular(BINARY, limits.MAX_MEMBER)
    require(binary.startswith(b'\x7fELF\x02\x01') and binary[18:20] == b'\x3e\x00', 'ELF x86_64')
    require(subprocess.check_output([BINARY, '--version'], timeout=10) == b'ontodoc 0.2.0\n',
            'wrong local binary version')
    data = compress(canonical_tar(binary, docs))
    require(len(data) <= limits.MAX_ARCHIVE, 'compressed size')
    record.update(binary_bytes=len(binary), binary_sha256=sha(binary), archive_sha256=sha(data))
    receipt = encode(record)
    directory.mkdir(mode=0o700)
    (directory / ASSET).write_bytes(data)
    (directory / 'SHA256SUMS').write_bytes(f'{sha(data)}  {ASSET}\n'.encode())
    (directory / 'validation.json').write_bytes(receipt)
    return sha(receipt)


def verify_candidate(directory, pin):
    receipt = read_regular(directory / 'validation.json', limits.MAX_RECEIPT)
    require(sha(receipt) == pin, 'receipt pin mismatch')
    record = json.loads(receipt, object_pairs_hook=limits.unique_object)
    expected, docs = inputs()
    require(isinstance(record, dict) and encode(record) == receipt and
            record.keys() == expected.keys() | {'binary_bytes', 'binary_sha256', 'archive_sha256'},
            'receipt layout')
    for key, value in expected.items():
        require(record[key] == value, f'candidate mismatch: {key}')
    data = read_regular(directory / ASSET, limits.MAX_ARCHIVE)
    require(sha(data) == record['archive_sha256'], 'archive_sha256 mismatch')
    require(read_regular(directory / 'SHA256SUMS', limits.MAX_RECEIPT) ==
            f'{sha(data)}  {ASSET}\n'.encode(), 'external checksum mismatch')
    with gzip.GzipFile(fileobj=io.BytesIO(data)) as gz:
        raw = gz.read(MAX_TOTAL + 1)
    require(len(raw) <= MAX_TOTAL, 'decompressed limit')
    size = record['binary_bytes']
    require(type(size) is int and 0 < size <= limits.MAX_MEMBER, 'binary size')
    binary = raw[512:512 + size]
    require(len(binary) == size and sha(binary) == record['binary_sha256'], 'binary_sha256 mismatch')
    require(raw == canonical_tar(binary, docs), 'archive contents mismatch')
    require(data == compress(raw), 'noncanonical compression')
    return binary


def stdio(command, cases):
    with subprocess.Popen([*command, 'serve'], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          bufsize=0) as server, selectors.DefaultSelector() as selector:
        writer, reader = server.stdin, server.stdout
        assert writer and reader
        selector.register(reader, selectors.EVENT_READ)

        def request(rid, method, params):
            msg = {'jsonrpc': '2.0', 'method': method, 'params': params}
            if rid is not None:
                msg['id'] = rid
            writer.write(encode(msg))
            if rid is None:
                return {}
            line = bytearray()
            deadline = time.monotonic() + 10
            while not line.endswith(b'\n'):
                remaining = deadline - time.monotonic()
                require(remaining > 0 and selector.select(remaining), 'stdio timeout')
                chunk = os.read(reader.fileno(), 65536)
                require(chunk and len(line) + len(chunk) <= 131073, 'stdio framing')
                line.extend(chunk)
            reply = json.loads(line)
            require(reply['jsonrpc'] == '2.0' and type(reply['id']) is int
                    and reply['id'] == rid and 'error' not in reply, 'stdio response')
            return reply['result']

        try:
            init = request(1, 'initialize', {'protocolVersion': '2025-06-18', 'capabilities': {},
                                             'clientInfo': {'name': 'candidate', 'version': VERSION}})
            require(init['serverInfo']['version'] == VERSION, 'MCP version')
            request(None, 'notifications/initialized', {})
            listed = request(2, 'tools/list', {})['tools']
            require(sorted(t['name'] for t in listed) == sorted(cases), 'tool list')
            for rid, (name, (args, expected)) in enumerate(cases.items(), 3):
                reply = request(rid, 'tools/call', {'name': name, 'arguments': args})
                block, = reply['content']
                # Sorted JSON preserves nested type differences that Python == hides.
                wanted = encode(expected)
                require(reply.get('isError', False) is False and block['type'] == 'text'
                        and encode(json.loads(block['text'])) == wanted
                        and ('structuredContent' not in reply
                             or encode(reply['structuredContent']) == wanted), f'parity: {name}')
            writer.close()
            require(server.wait(timeout=10) == 0 and not reader.read(1), 'stdio exit')
        finally:
            if server.poll() is None:
                server.kill()


def cli_cases(cli):
    require(cli('index')['committed'] is True, 'index')
    search = cli('search', 'interlock')
    hit, = search['results']
    chunk = hit['chunk_id']
    read = cli('read', chunk)
    cite = read['citation']
    verify = cli('verify', json.dumps(cite))
    status = cli('status')
    related = cli('related', chunk)
    require(status['fresh'] is True and type(status['documents']) is int and status['documents'] == 1
            and isinstance(related['neighbours'], list) and related['neighbours']
            and isinstance(read['text'], str) and 'interlock' in read['text']
            and isinstance(cite, dict) and encode(cite) == encode(hit['citation'])
            and verify['results'][0]['state'] == 'valid', 'CLI evidence')
    return {'status': ({}, status), 'search': ({'query': 'interlock'}, search),
            'read': ({'id': chunk}, read), 'related': ({'chunk_id': chunk}, related),
            'verify': ({'citations': [cite]}, verify)}


def smoke_candidate(directory, binary, previous=None):
    with tempfile.TemporaryDirectory() as temp:
        home = Path(temp)
        dest = home / '.local/bin/ontodoc'
        dest.parent.mkdir(parents=True)
        old = read_regular(previous, limits.MAX_MEMBER) if previous else b'#!/bin/sh\nexit 0\n'
        dest.write_bytes(old)
        dest.chmod(0o755)
        # Feed the actual installer only the two verified local assets. A
        # shell function takes precedence over any network curl on PATH.
        shim = '''
        curl() {
            while [ "$1" != --output ]; do shift; done
            case "$3" in
                "$BASE/$ASSET"|"$BASE/SHA256SUMS") cp -- "$PKG/${3##*/}" "$2" ;;
                *) exit 1 ;;
            esac
        }
        . ./install.sh
        '''
        env = dict(PATH='/usr/bin:/bin', HOME=temp, TMPDIR=temp, PKG=str(directory.resolve()),
                   ASSET=ASSET, BASE='https://github.com/ontograph/odoc/releases/download/v' + VERSION)
        subprocess.run(['sh', '-ec', shim, 'candidate', '--version', VERSION], cwd=ROOT, env=env,
                       check=True, timeout=30, stdout=subprocess.DEVNULL)
        backup, = dest.parent.glob('ontodoc.bak-*')
        try:
            require(read_regular(dest, limits.MAX_MEMBER) == binary, 'installed bytes')
            root = home / 'fixture'
            root.mkdir()
            (root / 'a.md').write_text('# A\n\ninterlock\n')
            command = [dest, '--root', root]

            def cli(*args):
                body = subprocess.check_output([*command, *args], timeout=10)
                require(len(body) <= 131072, 'CLI size')
                return json.loads(body)

            stdio(command, cli_cases(cli))
        finally:
            backup.replace(dest)
            require(read_regular(dest, limits.MAX_MEMBER) == old and os.access(dest, os.X_OK),
                    'rollback mismatch')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest='action', required=True)
    actions.add_parser('pack').add_argument('directory', type=Path)
    check = actions.add_parser('verify')
    check.add_argument('directory', type=Path)
    check.add_argument('--pin', required=True)
    check.add_argument('--smoke', action='store_true')
    check.add_argument('--previous', type=Path)
    args = parser.parse_args()
    try:
        if args.action == 'pack':
            print(pack_candidate(args.directory))
        else:
            require(args.smoke or not args.previous, '--previous needs --smoke')
            binary = verify_candidate(args.directory, args.pin)
            if args.smoke:
                smoke_candidate(args.directory, binary, args.previous)
                print('CLI and five tools; rollback OK')
            print('0.2.0 candidate bytes verified; no publication authority')
    except (ValueError, OSError, EOFError, KeyError, TypeError, IndexError, RecursionError,
            zlib.error, subprocess.SubprocessError) as error:
        parser.error(str(error))


if __name__ == '__main__':
    main()
