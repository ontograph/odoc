# Gap remediation evidence — 2026-12-19

## Follow-up decision — 2026-12-19

Owner approved the proposed order and limits: local stdio/loopback recovery (G11), deterministic client evidence (G17), synthetic capacity targets and exercise (G10), descriptive GR-5 protocol and synthetic controls only (G15), offline 0.2.0 candidate preparation (G09). No new study this cycle (G14); park hybrid work (G16). No publication, remote deployment, evaluation data access, model downloads or change to lexical defaults. No checksum authority or private reporting route was supplied. Earlier blocked states below are historical.

### G11 — local scope only

`python3 -B -m unittest discover -s tests -p test_active_docs.py` exit 1 (both guides lacked the support boundary), then 0 (6 passed). `CARGO_BUILD_JOBS=4 cargo test --locked --offline --test http recovery_after_refusal` exit 0. Existing behavior under synthetic damage: warm status fresh, independent CLI refused, cold listener refused all five calls but served its sibling. Stopped-service quarantine preserved pointers. Rebuild and source rollback restored exact artifacts and fresh citations without changing the sibling. No product change. `cargo fmt --check` exit 1 then 0 after assertion wrapping; `CARGO_BUILD_JOBS=4 cargo test --locked --offline --test http --test mcp` exit 0 (10 + 19); `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings` and `git diff --check` exit 0. `ONTOINDEX_AUTO_REFRESH=0 ontoindex detect-changes -r odoc --scope all` restricted to G11 paths exit 0, low; untracked plan, test and audit inspected separately. Existing start/tool_body test helpers MEDIUM/LOW, not edited. No ingress exercise.

### G17 — deterministic client control

`CARGO_BUILD_JOBS=4 cargo build --locked --offline` exit 0. `python3 -B -m unittest discover -s tests -p test_client_evidence.py` exit 1 for the missing guide link, then 0 (7 passed). `python3 -B -m unittest discover -s tests -p test_active_docs.py` exit 0 (6 passed); `git diff --check` and scoped `ONTOINDEX_AUTO_REFRESH=0 ontoindex detect-changes -r odoc --scope all` exit 0, low; untracked client guide, tests, audit and plan checked directly. No server API or proposal change.

`python3 -B "$TMPDIR/odoc-work-review.ciypXVJK/account.py" | cmp - "$TMPDIR/odoc-work-review.ciypXVJK/results.json"` exit 0. [Matrix](../docs/CLIENT_EVIDENCE.md) reproduces the synthetic stdio observation, not a replay of a client or a quality evaluation. strace counts successful reads beneath fixture roots in server processes; scan/target counts inferred from code and reconciled per file. SHA-256: debug binary `fba687bb39d299075492f92acef2001a36ac03f76d0414df194ac539b468aeff`, transient probe `a1244e86bbd66ca46f79058d73c033319db60ed5cc8621980b951fb2305d9233`, accounting `6a0b3cc6c50dbf1800285ef36b0d1db5a5e8dfaf88099f7ff02ecc226f1af900`, result `d6f54421f9ead19402bc470c1b001fe473fb4acef2623a6835550ef5cb9dd5d7`.

### G10 — measured, acceptance failed

[Pinned protocol](../docs/CAPACITY.md) and [capacity record](audit_session-2026-12-19-capacity.md). Independent run: all 61,200 warm offers succeeded, but B16 modified-span verification returned `cap_exceeded` rather than `stale` on CLI and HTTP in every repeat. Driver exit 1. G10 remains open; G15 and G09 remain queued.

### G10 disposition — 2026-12-20

Owner approved the test-only extension and closed the measurement with **failed** acceptance, releasing local G15 then G09, not capacity support. This supersedes the earlier open status, not the failed observation. See the [admission control](audit_session-2026-12-19-capacity.md#2026-12-20--admission-control-and-disposition).

### G15 — synthetic only, 2026-12-20

[Proposed protocol](../docs/GRAPHRAG_REVIEW_PLAN.md#gr-5-descriptive-protocol-proposal-g15-2026-12-20) and [three controls](../tests/gr5_synthetic.rs) distinguish candidate depth, descendant text, projection, sibling entrants, unjudged vs zero, rank/grade losses and paired uncertainty. A first fixture compared raw BM25 and normalized scores at zero fusion weight (exit 101); the contract is identical ordered IDs, not scores. No production edit. `CARGO_BUILD_JOBS=4 cargo test --locked --offline --test gr5_synthetic` passed all three after correction. That command, `cargo fmt --check`, `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings` and `git diff --check` exited 0. Scoped graph diff covered the tracked document only; inspected the untracked test directly. No evaluation payload was opened; owner approval of the protocol and separate scope are still required.

### G09 — offline 0.2.0 rehearsal, 2026-12-20

[Recipe](../docs/RELEASE_0.2.0_PLAN.md) · [candidate verifier](../scripts/verify_candidate.py) · [tests](../tests/test_candidate.py). Local build output under `target/release/ontodoc-0.2.0-offline/` (ignored, regenerable). Both scopes use base `042ed7561afdc347ada0219ae0d3f38d8ac91a48`; both commit fields are null because the source and packaging changes are not committed. These SHA-256 values bind this rehearsal only:

| Item | SHA-256 |
|---|---|
| Source map | `f3f9ac7fa5ba86b9c9c97dfb05acca9e75d0f01d554f745f8769e0d814e3095c` |
| Packaging map | `56ebbdb4c4aed259ccc6623db13e29c0b2371a1aeaf52973ec1a9e408a636e9f` |
| Binary | `7a2e48abbfeb581ec5a6fb51aa317345a27ec014db8f50edd6fa5416ed211c52` |
| `ontodoc-0.2.0-linux-x86_64-gnu.tar.gz` | `4905dae5b7399c27a0de81a6f60c8fb10ec0acd989fc90415534b9bc74e0926a` |
| `validation.json` (local `--pin`) | `58e00a874df0d6019952eab9a679e8e861bc729c730da66556a56292fda5ef8a` |

Rust 1.95.0 x86_64-unknown-linux-gnu, glibc 2.39, Python 3.12.3, zlib 1.3. `CARGO_BUILD_JOBS=4 RUSTFLAGS="--remap-path-prefix=$PWD=/src/ontodoc --remap-path-prefix=$HOME=/builder" cargo build --release --locked --offline` exited 0, `ontodoc 0.2.0`. Recipe pack twice and `cmp` of all three files exited 0. Same binary, not a second compilation. Separately checked ten regular members, modes, nine internal sums and file bytes. `python3 -B scripts/verify_candidate.py verify "$package" --pin "$pin"` and the same with `--smoke --previous "$previous"` exited 0 for the final output and an isolated 42-input copy with temporary Git index. Changing only copied `src/lib.rs` or `NOTICE` refused with exit 2 at the respective map. Smoke used the real installer with offline assets and temporary HOME, checked CLI and all five stdio responses and restored a copy of the pre-bump 0.1.2 executable (`1ab6140143055772ab00e309f41e763101d8fa22743ac80acfeafbd966f0e10d`). The live installation hash stayed unchanged.

`python3 -B -m unittest discover -s tests -p test_candidate.py` exited 1 before the module existed, then 0 (5 passed). The same command with `test_install.py`, `test_verify_release.py`, `test_package_licence.py`, `test_capacity.py` and `test_active_docs.py` exited 0 (13, 22, 2, 7 and 6 passed respectively). `CARGO_BUILD_JOBS=4 cargo test --all-targets --locked --offline` exited 0; repeat with `--quiet` gave 333 passed, four ignored (two timing tests, link census, lock child). `cargo fmt --check`, `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings` and `git diff --check` exited 0. Scoped graph diff was low for tracked paths only; new tools, tests, recipe and audit checked directly. The historical verifier stayed at `4832585efd75a72d9fe44f80dddcfe4deee8fe8e7b564558fcc183e91648eb93`.

No release, tag, remote work or capacity rerun. No authenticated checksum authority or confirmed private reporting channel. G14 and G16 remain holds; no new work follows automatically.

## Earlier evidence

[Review](../docs/ONTODOC_GAP_REVIEW_2026-12-19.md) · [cards](../docs/GAP_REMEDIATION_PLAN.md). Base `042ed7561afdc347ada0219ae0d3f38d8ac91a48`, dirty checkout. No release, installed executable replacement, real benchmark access or custody changes. OntoIndex stale/degraded: committed provenance unverified and enrichment unavailable; source inspection is authority. Used `odoc` committed context and upstream impact with tests before changes. Results include test edges and omit some real calls.

## G01 — retained writer

`Store.publish` and `Store.new` rated CRITICAL; `App.index`, `publish_inner`, namespace/maintenance and several read helpers HIGH. A single path comparison leaves a swap window; `/proc/self/fd` fallback conflicts with the reader contract. The App now derives a publication descriptor from the retained root and uses the existing Store protocol with relative operations. Public `Store::new` remains a path API for trusted callers. The trusted administrator still protects the internal store namespace during publication (service ADR lines 622–625); this is not protection against a hostile store administrator. Schema, canonical generation data, commit point and lock lifetime unchanged.

- `CARGO_BUILD_JOBS=4 cargo test --locked --lib publication_root` exit 101 before implementation: replacement CURRENT changed from `89c943f1…` to `f33daf09…`; exit 0 after, 3 passed. Covers first publish, existing refresh, explicit indexing and deterministic root swaps before candidate creation, pointer rename and pruning. Both store inventories, HISTORY, generation content and lock ownership checked.
- `CARGO_BUILD_JOBS=4 cargo test --locked --lib store::` exit 0, 50 passed, one ignored process helper. Includes canonical bytes, failure injection, recovery, idempotence and process locks.
- `CARGO_BUILD_JOBS=4 cargo test --locked --test http --test mcp` initially exited 101 (test-only fs import); corrected the import, exit 0, 7 HTTP and 18 MCP passed. `cargo fmt --check` and `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings` exit 0.
- Local Python subprocess probes against `./target/debug/ontodoc`, temporary Markdown only, exit 0. Repeated the review swap: `serve --auto-index` status fresh on updated `7ff0302b…`, replacement retained `7cf5ee39…`, fresh, zero updated and one replacement hit. Plain `serve` reported stale and kept both pointers. A loopback `serve-http` status after an edit reported stale and did not publish. No installed binary changed.
- `ONTOINDEX_AUTO_REFRESH=0 ontoindex detect-changes -r odoc --scope all --include-path src/store.rs --include-path src/corpus.rs --include-path src/cli.rs --include-path src/mcp.rs` exit 0, high, four files. `git diff --check` exit 0. Graph diff excludes untracked documents.

## G03 — complete lookup IDs

OntoIndex: `build_rooted` and `Generation.validate` CRITICAL, `validate_unique_ids` HIGH. Store and request admission share the 16 KiB ID bound. Check actual UTF-8 bytes before graph construction and on publication and decode, not just heading bytes. Existing affected stores fail closed; shorten the source path or headings and explicitly index. No schema, identity, ranking or wire changes.

- `CARGO_BUILD_JOBS=4 cargo test --locked --lib published_id` exit 101 before (one-byte overflow accepted), then 0, one passed. Nested empty parent slug, duplicate multibyte headings, 200-byte directory, ordinal 10, exact and one over. Invalid direct publication and decode refused; prior generation reloads.
- `CARGO_BUILD_JOBS=4 cargo test --locked --test http --test mcp --test cli` exit 0: 8 HTTP, 19 MCP and 9 CLI. Exact-size read/related, citation verification and rejected explicit rebuild. Additional local process probe of the combined multibyte fixture against `./target/debug/ontodoc` exit 0: CLI, stdio and HTTP returned equal JSON for 16,381-byte section and 16,384-byte chunk reads and related.
- `CARGO_BUILD_JOBS=4 cargo test --locked --lib store::` exit 0, 51 passed, one ignored helper. `cargo fmt --check` and `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings` exit 0.
- `ONTOINDEX_AUTO_REFRESH=0 ontoindex detect-changes -r odoc --scope all --include-path src/store.rs --include-path src/cli.rs --include-path tests/http.rs --include-path tests/mcp.rs --include-path README.md` exit 0, critical, five files (includes prior G01 edits); `git diff --check` exit 0.

## G02 — prospective standalone terms and candidate check

Owner confirmed authority, AGPL-3.0-only going forward, no change to earlier releases, separate Apache snapshot or third-party terms. User also confirmed complete-frame ADR 21 fallback (G04), citation-only verify (G06), and unchanged inclusion of the accounting proposal in the candidate checkout only (G13). No source publication, new version or deployment authorized.

`python3 -B -m unittest discover -s tests -p test_package_licence.py` exit 1 (MIT vs AGPL-3.0-only) then 0, two passed. `git show v0.1.2:LICENSE-APACHE | sha256sum` and comparison with restored bytes exit 0. `CARGO_BUILD_JOBS=4 cargo metadata --locked --offline --format-version 1 --no-deps` exit 0, AGPL-3.0-only. `git diff --check` exit 0. OntoIndex upstream: Cargo, README and deployment LOW; changelog and untracked checks not resolved. Scoped detect-changes low, also matched a nested README by name; Git confirms no evaluation edits.

`python3 -B checkout.py lic` in scratch used a separate empty Git object store/index, `git write-tree`, `git checkout-index -a -u`, `git diff-files --exit-code` and exact comparisons. Exit 0: tree `f6f0b0a511eb8891597f658517f8dde471668e1a`, 235 selected source, build, snapshot, test and notice files; both tests pass including all 198 manifest mappings. No live staging or commit. `CARGO_TARGET_DIR="$PWD/../target" CARGO_BUILD_JOBS=4 cargo build --locked --offline --release` in that checkout exit 0. `python3 -B archive.py lic` exit 0: scratch-only tar.gz verified byte-for-byte against all 38 members (26 Rust sources, Cargo manifest/lock, toolchain, installer, README, changelog, deployment, four licence/notice files, executable). Archive SHA-256 `1f07cac0d1c80e396e2d5cb0fbc97bdc09e1a3a0bcbcd2b7eaf5c04761fe51b7`; binary `a6f169bd0daaf7d61a077dcc63d3ec18fd37296f623ef547241e00d696fd9987`. This checks licence consistency before G04, not a G09 distribution recipe, legal opinion or a deployable source offer.

### Earlier snapshot-only check

Restored `LICENSE-APACHE` from `v0.1.2:LICENSE-APACHE` only. `git show v0.1.2:LICENSE-APACHE | sha256sum` and `git show v0.1.2:LICENSE-APACHE | cmp - LICENSE-APACHE` exit 0; 10,926 bytes, `d17f227e4df5da1600391338865ce0f3055211760a36688f816941d58232d8dc`. `python3 -B` comparison of size and SHA-256 for every unique `COPY_MANIFEST.json` file (only `LICENSE` mapped to `LICENSE-APACHE`) exit 0, 198/198 matched locally; `git diff --check` exit 0. No changes to donor, manifest, NOTICE or root terms. Standalone AGPL v3 file versus MIT metadata still requires owner resolution. No clean checkout or candidate archive tested.

## G07 — visible support

`CARGO_BUILD_JOBS=4 cargo build --locked`, `python3 -B -m unittest discover -s tests -p test_client_evidence.py` (2 passed) and `git diff --check` exited 0. `ONTOINDEX_AUTO_REFRESH=0 ontoindex detect-changes -r odoc --scope all --include-path tests/test_client_evidence.py --include-path README.md` exit 0, README only; verified untracked fixture by execution. Literal fixture phrases only: the parent's valid span lacked its child's sentence, present in the child. After movement the old offsets no longer sufficed. Three oversized blocks had valid citations but no visible late match. No agent outcome claim or new API.

## G08 — sections versus chunks

`python3 -B -m unittest discover -s tests -p test_client_evidence.py` exit 0, 3 passed. Synthetic lexical CLI only. Two searches and one batch verification (128 KiB per reply): raw default 10 chunks / 1 section / 10 visible matches / 10 valid; first occurrence per section in the 13 hits returned for top 50: 2 / 2 / 2 / 2. OntoIndex rated `rank_sections_to` HIGH; traced, not edited or run. Same scoped detect-changes as G07 and `git diff --check` exited 0. No historical scores recalculated.

## G12 — build expansion

OntoIndex `build_rooted`, `parse_sections` and `chunk_sections` CRITICAL. Scope: store admission during expansion, no change to chunk packing, IDs, canonical output or public parser signatures. Eight-record controls reloaded. With a 200-byte directory, 2,000 headings and 128 oversized blocks hit the count cap at section and chunk admission respectively. Eight headings with a shared 4,096-byte parent previously got past build despite the repeated strings alone exceeding 64 KiB. Now the section string charge refuses before graph construction. Prior CURRENT, HISTORY, index and meta bytes stayed identical.

- `CARGO_BUILD_JOBS=4 cargo test --locked --lib build_expansion` exit 101 before, 0 after (1 passed). `/usr/bin/time -f "maxrss=%M KiB" target/debug/deps/ontodoc-8f0c133acd65a975 build_expansion --test-threads=1` before 22,516 KiB (exit 101), after 18,324 KiB (exit 0, below fixture ceiling). Single debug process observations, not a speed or memory improvement claim. The lower bound charges ID, path, headings and anchor/section ID; the complete serialized cap still applies. Source scanning, per-file block vectors, graph and tiers are not a process-wide RSS guarantee.
- `CARGO_BUILD_JOBS=4 cargo test --locked --lib` exit 0, 252 passed, four ignored. `cargo fmt --check`, `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings`, `git diff --check` and `ONTOINDEX_AUTO_REFRESH=0 ontoindex detect-changes -r odoc --scope all --include-path src/store.rs --include-path src/parse.rs --include-path src/chunk.rs` exited 0 (critical, three files).

## G04 — complete frame fallback

OntoIndex `structured` and `OntoDocServer.build` HIGH, `blocking` MEDIUM (all five handlers). ID stays request-local; router, admission and immutable snapshot remain shared. Measure the native JSON-RPC envelope once under the permit, reserving LF on both transports, and reuse the exact remaining budget for text-only and shrink checks. Final wire guards remain in place. No HTTP body reread or larger collection bound.

`CARGO_BUILD_JOBS=4 cargo test --locked --test http complete_` exit 101 before (65,000-byte read refused), 0 after (one passed). Numeric ID and escaped, multibyte string IDs; both transports matched, including at the duplicate boundary ±1 byte for each of five tools, and exact-ID typed errors. `CARGO_BUILD_JOBS=4 cargo test --locked --lib --test mcp --test http` exit 0 (252 library, 19 stdio, 8 HTTP passed, four ignored). `cargo fmt --check`, `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings`, `git diff --check` and `ONTOINDEX_AUTO_REFRESH=0 ontoindex detect-changes -r odoc --scope all --include-path src/mcp.rs --include-path tests/http.rs` exit 0 (low diff, includes earlier edits).

## G06 — ADR 22 citation-only exception

Owner approved citation-only `verify` on CLI and both MCP transports. `status` retains the full admitted-path/hash comparison; indexed skip counts and the stdio auto-index preflight are separate. No runtime or schema change. ADR file upstream HIGH (many documentation references), HTTP tests LOW; inspected App, cite, store and server paths directly. `CARGO_BUILD_JOBS=4 cargo test --locked --test http citation_freshness` exit 0, one passed. New matrix covers valid bytes despite unrelated admission, same-size cited edit, invalid UTF-8 skip, explicit refresh, old-generation refusal, reacquisition and auto-index on `verify` itself. CLI and plain stdio matched HTTP; auto-index never ran on HTTP.

`CARGO_BUILD_JOBS=4 cargo test --all-targets --locked` exit 0, 328 passed, four ignored. `cargo fmt --check`, `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings`, `git diff --check` and `ONTOINDEX_AUTO_REFRESH=0 ontoindex detect-changes -r odoc --scope all --include-path tests/http.rs --include-path .memory-bank/ADR_ONTODOC_SERVICE.md --include-path README.md` exit 0 (low diff).

## G13 — initial local corrections

Corrected the auto-index implementation status and revision 3 count without changing the service contract. Replaced the ignored report link with the aggregate companion. Preserved the existing local accounting proposal and its owner's link verbatim. `python3 -B -m unittest discover -s tests -p test_active_docs.py` exit 1 before (two stale summaries) then 0, four passed. `ONTODOC_TRACKED_DOCS=1 python3 -B -m unittest discover -s tests -p test_active_docs.py` exit 1: the local proposal, client check, Apache file, review, tracker and this audit are not tracked. No claim about a clean checkout. `git diff --check` and `ONTOINDEX_AUTO_REFRESH=0 ontoindex detect-changes -r odoc --scope all --include-path README.md --include-path .memory-bank/ADR_ONTODOC_SERVICE.md --include-path .memory-bank/MEMORY.md --include-path .memory-bank/project_pending-tasks.md --include-path tests/test_active_docs.py` exit 0; low, untracked test omitted.

Final code validation: `CARGO_BUILD_JOBS=4 cargo test --all-targets --locked` exit 0 (252 library and 75 integration passed, four ignored); `CARGO_BUILD_JOBS=4 cargo build --locked`, `python3 -B -m unittest discover -s tests -p "test_*.py"` (42 passed, local link mode), `cargo fmt --check` and `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings` exit 0. No release build, real corpus migration, quality benchmark or external deployment.

### G13 — candidate checkout and current dispositions

Owner authorized including the proposal unchanged, not adopting it. `python3 -B -m unittest discover -s tests -p test_active_docs.py` exit 1 on missing count summary, then 0, five passed. `python3 -B checkout.py docs2` exit 0: isolated Git index checkout (372 files, tree `5724fdbe61ddb4b24372b77c9fc2c9853c076f18` before status closeout), no external evaluation data. `ONTODOC_TRACKED_DOCS=1 python3 -B -m unittest discover -s tests -p test_active_docs.py` there exit 0. `sha256sum` on proposal in both trees exit 0, `d67839095ce26b92628bb105f3b302673fd472ca8558d22a02a3798f8034d2e0`. This is not a claim that the live index or HEAD contains new files. `git diff --check` and `ONTOINDEX_AUTO_REFRESH=0 ontoindex detect-changes -r odoc --scope all --include-path tests/test_active_docs.py --include-path .memory-bank/project_plan-current.md --include-path .memory-bank/project_pending-tasks.md --include-path docs/GAP_REMEDIATION_PLAN.md` exit 0, low; untracked test and plan checked separately.

Final runtime cross-check: `CARGO_TARGET_DIR="$PWD/../target" CARGO_BUILD_JOBS=4 cargo build --locked --offline --release` in docs2 and `python3 -B archive.py docs2` exit 0. Same 38-member local licence check, archive SHA-256 `57bd46a99ffa5fc0326eeb38bb447fb1785bf8eec2d6970b7946784859c3498b`, binary `8bb43f471398444fc5786cb3642d719e35b59d949ab112083575813ca85bb388`. `python3 -B -m unittest discover -s tests -p "test_*.py"` exit 0, 45 passed locally. No new release identity, installation, shared deployment or evaluation run. G09–G11 and G14–G17 remain on hold, not implicit approvals.

## G18 — retained deferrals

`python3 -B` YAML and link check exit 0 after limiting the link count to the four family rows rather than including the review pointer. Matched all 18 review IDs exactly once across cards and decision holds. Each family cites a tracked source and keeps an explicit reopening condition. `git diff --check` and `ONTOINDEX_AUTO_REFRESH=0 ontoindex detect-changes -r odoc --scope all --include-path docs/GAP_REMEDIATION_PLAN.md --include-path .memory-bank/project_plan-current.md --include-path .memory-bank/audit_session-2026-12-19-gaps.md` exit 0; graph covered only the tracked status file. No optional feature reopened. Existing AGENTS.md and CLAUDE.md edits remain outside the write set.

## G05 — executable installer

`sh -n install.sh` exit 0. `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests -p test_install.py` exit 1 before (three failures), then exit 0, 13 passed. Offline downloads only. The identical-binary shortcut requires an executable file and a successful matching version. Staging checks the copy on the target filesystem before backup and replacement. Tests cover a 0644 destination, a link to identical 0644 bytes without changing the target, genuine no-backup reinstall, staging failure and cleanup. `InstallTests.invoke` MEDIUM; shell branch inspected directly. `ONTOINDEX_AUTO_REFRESH=0 ontoindex detect-changes -r odoc --scope all --include-path install.sh --include-path tests/test_install.py` exit 0, low; `git diff --check` exit 0.
