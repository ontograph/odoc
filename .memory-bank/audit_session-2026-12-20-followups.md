# Local follow-ups — 2026-12-20

Owner approved local licence regression tests, then B16 verifier remediation and synthetic tests, serially. Preserve safety limits and stop for approval if the service ADR must change. No real evaluation, history changes, remote writes or distribution. Baseline `042ed7561afdc347ada0219ae0d3f38d8ac91a48` with pre-existing local changes. The dated gap inventory stays intact.

## L1 — local licence regression

`tests/test_package_licence.py` now checks the header and licence section independently and distinguishes the earlier MIT releases and the separately licensed Apache snapshot. It rejects the observed stale package and snapshot claims even when the correct badge remains. This is a targeted prose regression, not a general licence classifier. No README or upstream changes.

- Isolated `python3 -B -c` mutation probe, exit 1 before: the original `test_standalone` accepted both old clauses from `git show HEAD:README.md` (lines 337 and 339) independently, a wrapped MIT grant and both old paragraphs together. After: exit 0. Final ten controls accepted current, wrapped, historical and dependency wording; rejected those four contradictions, a hyphenated grant and an imprecise badge.
- `python3 -B -m unittest discover -s tests -p test_package_licence.py -v` exit 0 (2 passed, including original manifest checks). `python3 -B -m unittest discover -s tests -p test_active_docs.py` exit 0 (6 passed, local mode). `git diff --check` exit 0. No Rust change or build for L1.
- Two read-only `deepseek-flash` reviews, model recorded by Hermes. OntoIndex omitted dirty sources and could not resolve the untracked test (UNKNOWN); scoped detect-changes saw only the tracked status files (low). Checked the test and plan directly.

## B16 — synthetic budget regression passed, remediation blocked

The service ADR (lines 539, 545–549, 572–575) caps actual SHA work and requires precharging every original-span and relocation candidate SHA. `src/cite.rs:237–264` checks the original offset, then every window including the first again. The tests at lines 683–731 count both. The ADR does not explicitly settle whether a proof of identical ranges can eliminate relocation SHA calls. Two contract reviewers read the rule conservatively. No decision was received on reuse. No verifier, limit, admission, freshness or ADR change.

For a 1,163-byte span and 2,096,128-byte changed file, exhaustive absence checking would take 2,094,966 windows plus the original check (2,436,446,621 SHA input bytes). Only 115,406 calls of that length fit the byte limit. `test_recovery_large` still observes `cap_exceeded` on CLI and loopback HTTP, not `stale`, and checks that reload, reacquisition and restoration succeed. This is a one-file reproduction, not a new G10 run.

`tests/test_capacity.py:70` adds two real indexed siblings. The changed file uses fixed-width, unique counters so repeated paragraphs cannot hide budget regressions. At 116,566 bytes the ordered CLI and HTTP batch returns valid then stale. At 116,567 bytes both citations succeed separately on CLI; both batch orders refuse with `cap_exceeded` on CLI and HTTP, with no CLI stdout. Existing moved and duplicate controls remain. No change to the workload generator or historical findings.

Four read-only `deepseek-flash` reviews (contract and synthetic controls), models checked in Hermes. Committed OntoIndex impact HIGH on `verify_bytes_with`, LOW on `verify_with` and `verify`, UNKNOWN on untracked Python tests. Dirty sources omitted and provenance unverified. Source trace: `src/mcp.rs:641` and `src/cli.rs:1130–1152` share the verifier. Checked untracked files directly.

Validation, all exit 0:

- `CARGO_BUILD_JOBS=4 cargo test --locked --offline --lib cite::` (14 passed).
- `CARGO_BUILD_JOBS=4 cargo build --release --locked --offline` (local build only; no repack).
- `python3 -B -m unittest discover -s tests -p test_capacity.py -v` (7 baseline; 8 after rebuild and test addition, no skips). The new test is a passing safety control, not a reproduction of successful B16 recovery.
- `cargo fmt --check`, `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings`, `python3 -B -m unittest discover -s tests -p test_active_docs.py` (6 local checks) and `git diff --check`.

No full capacity series, release verification, held-out evaluation or deployment. To resume, resolve whether exact equality within one read may eliminate repeated hashes. Keep original and first relocation checks separate, bound comparisons, preserve ambiguity at distinct offsets and precharge all actual SHA work across the batch.

## Approved sequence: JSON checker, then B16

Owner approved the local checker fix and tests first, then the B16 rule change, implementation and tests. No other decisions reopened.

`python3 -B -m unittest discover -s tests -p test_capacity.py -v -k test_json_types` exited 1 (eight failures), then 0. ID, error flag and nested structured substitutions are now invalid. A mistyped text body cannot supply success number 1,000. The local status replay (`python3 -B` with disposable `repro.py`) exited 1 before and 0 after: only `fresh: true`, not `false` or `1`, matched the true control. The checker compares sorted JSON encodings after decoding, preserving object key order independence. This synthetic substitution says nothing about historical frames.

Exit 0: `CARGO_BUILD_JOBS=4 cargo build --release --locked --offline`, `python3 -B -m unittest discover -s tests -p test_capacity.py -v` (9, none skipped), `python3 -B -m unittest discover -s tests -p test_active_docs.py` (6), `git diff --check`. At this stage the verifier still refused large recovery.

## B16 — local recovery fixed under ADR revision 23

The original offset and first relocation remain independent checks. A 256-entry first-byte table suggests an earlier start; only exact byte comparisons prove equivalent windows. Each skipped start maps to a strictly earlier one, even across overlap. If the copied starts include the single previously found match, its copy makes the result ambiguous. The comparison allowance is twice the current file length, including misses. Unproven windows take the normal precharged SHA path. No reuse across reads or change to the batch limits.

Four read-only `deepseek-flash` reviews across JSON and B16 (session models checked). OntoIndex upstream risk HIGH for `verify_bytes_with`, including the shared batch and direct byte paths. The index omitted dirty sources including the Python files; checked those directly.

Before implementation the focused Rust suite exited 101 (two new failures: SHA budget and only one read); `python3 -B -m unittest discover -s tests -p test_capacity.py -v -k test_recovery_large -k test_verify_work_boundary` exited 1 (`cap_exceeded` instead of `stale`, distinct-window control passed), then 0. Final checks, all exit 0:

- `CARGO_BUILD_JOBS=4 cargo test --locked --offline --lib cite::` — 18 passed, including 7,680 comparisons against an exhaustive window oracle, proof exhaustion, overlap and cross-read controls.
- `CARGO_BUILD_JOBS=4 cargo build --release --locked --offline` — local binary SHA-256 `93dc402f2afbd2ec2ba5a3deb6c3a942d14328254657bba708a161453542e65c`.
- `python3 -B -m unittest discover -s tests -p test_capacity.py -v` — 9 passed, no skips. Unique counter tails keep the original byte-budget boundary observable without changing the B16 generator.
- `CARGO_BUILD_JOBS=4 cargo test --locked --offline --test mcp --test http` — 19 MCP and 10 HTTP passed.
- `cargo fmt --check`, `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings`, `python3 -B -m unittest discover -s tests -p test_active_docs.py` (6), `git diff --check`.

Supplemental disposable check: `python3 -B /home/er77/.hermes/cache/scratch/odoc-recovery-t8ak6tz4/check.py` initially exited 1 because the duplicate fixture was 2,097,292 bytes, over the 2 MiB limit. Kept it as an oversized refusal control and trimmed only the tail for a separate in-bounds duplicate. Rerun exited 0 on 16 × 2,096,128-byte B16: CLI, stdio and loopback HTTP agreed on original valid, edited stale, shifted moved, duplicate stale, restored valid, and atomic `cap_exceeded` for oversized and exhausted inputs. Successful batches included an unchanged valid sibling. Separate driver recovery passed changed, reload, reacquired and restore checks; restored artifact hashes matched. Scratch report SHA-256 `57edfb7486f52c0f53f11bb1399303dc2f57e268254dc4407c931f0b3b7ae73f`.

No full capacity series, candidate repack, publication or evaluation. The historical G10 failure stands.

## Candidate verifier

Owner selected verifier correction, then local refresh preserving G09. Neither changes the service or authorizes distribution. OntoIndex omitted the untracked verifier and tests; upstream risk unknown. Source traced `main` through smoke, CLI evidence and stdio; both Python files affect packaging identity.

`python3 -B -m unittest discover -s tests -p test_candidate.py -k CandidateEvidenceTests -v` exited 1 (eight stdio subtests), then 0, then 1 (nine CLI subtests after extracting the existing checks), then 0 (both tests). Sorted encoded JSON distinguishes nested booleans, integers and floats. Text-only fallback and reordered keys pass. CLI types are checked before using the results as stdio expectations.

`python3 -B /home/er77/.hermes/cache/scratch/ontodoc-refresh.Vo11z6dS/boundary.py` exited 0 with the existing local binary. Isolated CLI/stdio evidence block, one recorded substitution per case: 0/8 CLI and 0/4 stdio false accepts versus 5/8 and 4/4 before. Valid control accepted; wrong freshness and count refused. Synthetic malformed replies, not observed product errors. No installer in this check.

`python3 -B -m unittest discover -s tests -p test_active_docs.py` first exited 1 because both status files linked the tracker twice. Removed duplicate links; six checks and `git diff --check` exited 0. Two deepseek-flash review attempts returned no usable review within budget; no reviewer sign-off claimed.

## Offline refresh

Local output: `target/release/ontodoc-0.2.0-refresh/`. Both scopes use base `042ed7561afdc347ada0219ae0d3f38d8ac91a48`; both commit fields null (dirty). Remapped build on native x86_64 GNU, Rust 1.95.0, glibc 2.39, Python 3.12.3, zlib 1.3. Builder pins, SHA-256:

| Input or output | Digest |
|---|---|
| Source map | `f42aab19a00dbac0d7b743d483860a465d364ee4a84edc44041a8513685952de` |
| Packaging map | `0c00f628875ba6fb537c4f33adc4bd2f9d4a3d0b93f825c404734fa0902978e3` |
| Binary | `3aef8bcd37b355796b15f1be655bca527f85b13ec1ee2713bca9a643a250f47f` |
| Archive | `3242643726c71f606fbe138b3a5d7a96c361e33820f3845d14bde80e6ab4418c` |
| `validation.json` (local `--pin`) | `0c3325153e7c2e4d67d26fa278bb793cb68b1b15881f7e2c688453afbea3eb03` |

Commands below exited 0:

- `CARGO_BUILD_JOBS=4 RUSTFLAGS="--remap-path-prefix=$PWD=/src/ontodoc --remap-path-prefix=$HOME=/builder" cargo build --release --locked --offline`; `target/release/ontodoc --version` reported 0.2.0.
- `python3 -B -m unittest discover -s tests -p test_candidate.py` (7), also with `test_install.py` (13), `test_verify_release.py` (22), `test_package_licence.py` (2), `test_capacity.py` (9), `test_active_docs.py` (6). No skipped Python tests.
- `python3 -B scripts/verify_candidate.py pack "$work/first"` and the same for `second` gave identical pins. `cmp` matched the archive, SHA256SUMS and receipt, including the final copy. Independent tar check matched 10 regular entries, modes, timestamps, contents and 9 internal sums. One binary packed twice, not a reproducible compilation claim.
- `CARGO_BUILD_JOBS=4 cargo test --all-targets --locked --offline`: 337 passed, 4 ignored (two timing tests, link census, lock child). `cargo fmt --check`, `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings`, `git diff --check`.
- `python3 -B scripts/verify_candidate.py verify "$package" --pin "$pin"`, then the same with `--smoke --previous "$previous"` in a separate copy of the 42 scoped inputs with temporary Git index and again on final output. Offline installer, disposable HOME, CLI and five stdio tools passed. Restored prior 0.1.2 bytes and executability (`1ab6140143055772ab00e309f41e763101d8fa22743ac80acfeafbd966f0e10d`). Live executable and all three [original G09 files](audit_session-2026-12-19-gaps.md) matched preflight hashes afterwards.

No live install, release, real evaluation, or capacity series. G10 acceptance remains failed. This pin checks local integrity, not origin or distribution authority.
