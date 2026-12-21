# OntoDoc 0.2.0 — packaging and release verification

[G09](GAP_REMEDIATION_PLAN.md) prepared a local rehearsal, not a publishable artifact. Build a new package after the release commit is clean; do not relabel or upload the rehearsal. The [post-fix G10 run](../.memory-bank/audit_session-2026-12-21-g10-revalidation.md) passed on its own pinned local build and synthetic workload, not on the final release archive. No remote deployment or retrieval-quality claim. The standalone package is AGPL-3.0-only; historical grants and the separately licensed snapshot are unchanged.

## Inputs and trust

Use a trusted, quiescent local Git checkout, native Linux x86_64 GNU (glibc 2.39+, kernel 5.6+ with openat2, libgcc_s), Rust 1.95.0, cached locked dependencies, Python 3.12 and GNU tools. Do not use a package-supplied verifier. The [candidate script](../scripts/verify_candidate.py) imports only generic local limits, inventory, hashing and Git helpers from the unchanged [historical verifier](../scripts/verify_release.py). Its 0.1.0 pins never apply here.

The local trust input is the builder's SHA-256 of `validation.json`, retained independently of the archive. The [gap audit](../.memory-bank/audit_session-2026-12-19-gaps.md) records the historical rehearsal pin, which does not apply to a new build. The receipt binds the binary and archive digests, version, relative install path, and two independent identities:

- Source: Cargo manifest, lock, toolchain and exact `src/` inventory and bytes.
- Packaging: the listed documentation and notices, installer, both verification scripts, candidate tests and this recipe. Each scope hashes a canonical sorted JSON map of path to SHA-256. The Git base is recorded separately for each. A commit field is null unless that scope matches the tracked Git bytes at HEAD; a dirty rehearsal is **not** a committed release. For this single-checkout recipe both scopes must be clean at the same commit before any release consideration. A later packaging-only or source change requires new pins, not relabeling these bytes.

Publish only from clean tracked inputs at the exact public source commit. Verify the archive against the locally retained receipt pin, run the temporary install, five-tool smoke and rollback, and include the applicable licences and notices. A separate checksum authority and a configured private reporting channel are not publication gates for 0.2.0. Checksums shipped with the archive detect corruption; they do not independently authenticate the publisher. Do not direct vulnerability reports to public tickets by default.

## Local preparation

From the repository root, use a private scratch directory on an executable filesystem. Keep an existing trusted previous binary outside the build tree. `pack` runs the trusted local build's version check, refuses an existing output directory and prints the receipt pin. Retain the pin independently; do not generate it from an incoming package.

```sh
work=$(mktemp -d "$TMPDIR/ontodoc-020.XXXXXXXX")
CARGO_BUILD_JOBS=4 RUSTFLAGS="--remap-path-prefix=$PWD=/src/ontodoc --remap-path-prefix=$HOME=/builder" cargo build --release --locked --offline
python3 -B -m unittest discover -s tests -p test_candidate.py
python3 -B scripts/verify_candidate.py pack "$work/first"
python3 -B scripts/verify_candidate.py pack "$work/second"
for f in ontodoc-0.2.0-linux-x86_64-gnu.tar.gz SHA256SUMS validation.json; do cmp "$work/first/$f" "$work/second/$f" || exit 1; done
```

Use the same Python/zlib versions for byte comparison. The USTAR archive has fixed order and zero timestamps/owner IDs, a single executable `ontodoc-0.2.0/bin/ontodoc` (0755), documents, licences, notices and internal SHA256SUMS (0644). Gzip has no filename and mtime zero. Exact repacking of one binary is **not** a reproducible compiler build or proof of its source provenance. Withdraw any partial output on error.

## Verify and test rollback

Use a separate trusted copy of the exact scoped inputs and Git base, with `package` pointing to the received directory and `pin` taken from the independent record. No Cargo build is needed for verification. The first command checks bytes without executing the archive; stop on any mismatch. The second requires a trusted executable and a trusted prior regular binary at `previous`.

```sh
python3 -B scripts/verify_candidate.py verify "$package" --pin "$pin"
python3 -B scripts/verify_candidate.py verify "$package" --pin "$pin" --smoke --previous "$previous"
```

The check bounds bytes before decompression and compares the entire regenerated archive, including padding and metadata. No archive path is used to write files. Smoke exercises the real installer with a local-only curl substitute in a temporary HOME, checks `.local/bin/ontodoc` against verified bytes, indexes disposable Markdown, compares CLI results with all five stdio tools, then atomically restores the installer's backup and checks bytes and executability. Omitting `--previous` uses only a disposable test executable. No live install is modified. On failure stop, preserve the original binary, withdraw only this candidate and rebuild in a fresh directory after review. Do not remove historical artifacts or alter the verification budget.

## Publish

Stage the archive, `SHA256SUMS` and `validation.json` in a GitHub draft for `v0.2.0` targeting the receipt's exact public commit. Download the draft assets and compare their bytes with the verified local copies before publishing. After publishing, check the tag target, release status and asset bytes, then run `install.sh --version 0.2.0` in a disposable HOME using the public downloads.
