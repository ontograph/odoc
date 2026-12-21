# Gap remediation — 2026-12-19

Authority: user instruction to proceed with [the gap review](ONTODOC_GAP_REVIEW_2026-12-19.md), subject to the [service ADR](../.memory-bank/ADR_ONTODOC_SERVICE.md) and repository rules. The review stays a dated finding, not a mutable tracker. Use one card at a time; blocked decisions do not authorize an alternative contract. No distribution, corpus migration or evaluation run.

```yaml
manager_loop:
  authority: true
  status: closed
  selection_policy: active_next_task-first
  active_next_task: null
  reopen_gate: Further holds require explicit approval and scoped cards.
  max_in_flight: 1
  dispatch_mode: manual
tasks:
  G01:
    title: Bind App publication to the retained corpus directory
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'Three regression cases plus store, protocol, fmt and clippy passed. See audit_session-2026-12-19-gaps.md G01.'
    depends_on: []
    allowed_write_set: [src/corpus.rs, src/cli.rs, src/store.rs, src/mcp.rs, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/project_architecture.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['CARGO_BUILD_JOBS=4 cargo test --locked --lib publication_root', 'CARGO_BUILD_JOBS=4 cargo test --locked --lib store::', 'CARGO_BUILD_JOBS=4 cargo test --locked --test http --test mcp', 'cargo fmt --check', 'CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings']
    expected_evidence: Root rename before initial and existing-store refresh, explicit App publication and mid-transaction replacement; independent reread of both inventories, pointers and content, lock and plain reader controls.
    rollback: Revert only G01 hunks; stop auto-index before root swaps.
  G03:
    title: Refuse derived IDs that cannot be used by clients
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: '16 KiB round trips on all interfaces; over-limit build, direct publication and decode refused. See audit_session-2026-12-19-gaps.md G03.'
    depends_on: [G01]
    allowed_write_set: [src/store.rs, src/cli.rs, tests/mcp.rs, tests/http.rs, README.md, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/project_architecture.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['CARGO_BUILD_JOBS=4 cargo test --locked --lib published_id', 'CARGO_BUILD_JOBS=4 cargo test --locked --test http --test mcp --test cli', 'cargo fmt --check', 'CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings']
    expected_evidence: Byte boundaries, nested/empty/duplicate slugs, long paths, multibyte and multi-digit ordinal, preserved pointer on rejection, valid CLI and MCP round trips. No identity change.
    rollback: Revert only G03 hunks; retain prior generation.
  G05:
    title: Reject unusable identical install or safely replace it
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: '13 offline tests passed including executable and symlink controls; audit_session-2026-12-19-gaps.md G05.'
    depends_on: []
    allowed_write_set: [install.sh, tests/test_install.py, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['sh -n install.sh', 'PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests -p test_install.py']
    expected_evidence: Offline reinstall with missing execute bits, symlink target untouched, executable version, backup and refusal controls.
    rollback: Revert only installer and fixture hunks.
  G02:
    title: Apply prospective AGPL-3.0-only terms and verify separate snapshot provenance
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'Isolated index checkout, 198 original records, Cargo metadata and 38 local candidate members verified. No publication.'
    decision: Owner confirmed authority and AGPL-3.0-only for standalone work going forward. Preserve historic grants and third-party notices.
    depends_on: []
    allowed_write_set: [LICENSE-APACHE, Cargo.toml, README.md, docs/DEPLOYMENT.md, CHANGELOG.md, tests/test_package_licence.py, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['git show v0.1.2:LICENSE-APACHE | sha256sum', 'python3 -B -m unittest discover -s tests -p test_package_licence.py', 'CARGO_BUILD_JOBS=4 cargo metadata --locked --offline --format-version 1 --no-deps', 'CARGO_BUILD_JOBS=4 cargo build --locked --offline --release', 'python3 -B (isolated checkout and archive licence checks)', 'git diff --check']
    expected_evidence: All 198 mapped records, standalone metadata and notices agree in a clean checkout and local candidate archive. No historical verifier, version, tag, distribution or donor changes.
    rollback: Withdraw the candidate and revert only G02 edits; do not substitute other terms without an owner decision.
  G04:
    title: Budget both copies and text fallback against complete MCP responses
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'Real HTTP and stdio both pass the original 65,000-byte case and five-tool exact boundary sweep. See G04 audit.'
    depends_on: []
    allowed_write_set: [src/mcp.rs, tests/http.rs, README.md, .memory-bank/ADR_ONTODOC_SERVICE.md, .memory-bank/project_architecture.md, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['CARGO_BUILD_JOBS=4 cargo test --locked --test http complete_', 'CARGO_BUILD_JOBS=4 cargo test --locked --lib --test mcp --test http', 'cargo fmt --check', 'CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings', 'git diff --check']
    expected_evidence: Exact ID, no lost text when one copy fits, bounded raw stdio and HTTP replies, five shapes and errors.
    rollback: Revert only envelope sizing and focused tests; retain final transport caps.
  G06:
    title: Record the citation-only exception and test freshness and recovery
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'ADR 22 and cross-transport citation, skips, generation and auto-index checks passed; no runtime change.'
    depends_on: []
    allowed_write_set: [tests/http.rs, README.md, .memory-bank/MEMORY.md, .memory-bank/ADR_ONTODOC_SERVICE.md, .memory-bank/project_architecture.md, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['CARGO_BUILD_JOBS=4 cargo test --locked --test http citation_freshness', 'CARGO_BUILD_JOBS=4 cargo test --all-targets --locked', 'cargo fmt --check', 'CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings', 'git diff --check']
    expected_evidence: CLI, stdio and HTTP matrix; auto-refresh only for opted-in stdio; no retrieval or hashing changes.
    rollback: Revert only G06 tests and documentation; retain existing checks.
  G07:
    title: Check visible support independently of byte validity
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'Two synthetic tests, including three oversized block types. Client guidance only; see audit G07.'
    depends_on: [G03]
    allowed_write_set: [tests/test_client_evidence.py, README.md, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['CARGO_BUILD_JOBS=4 cargo build --locked', 'python3 -B -m unittest discover -s tests -p test_client_evidence.py', 'git diff --check']
    expected_evidence: Synthetic late paragraph/code/table, summary, visible evidence, truncation and moved citation. No new fields or endpoints.
    rollback: Remove the new fixture and guidance only.
  G08:
    title: Compare default hits with the distinct-section projection
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'Reproduced 10 hits from one section versus 2 distinct among 13. See audit G08.'
    depends_on: [G07]
    allowed_write_set: [tests/test_client_evidence.py, README.md, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['python3 -B -m unittest discover -s tests -p test_client_evidence.py', 'git diff --check']
    expected_evidence: Fixed call and byte budget; synthetic raw, distinct, visible and verified counts. No evaluation payloads or scoring.
    rollback: Revert only the projection fixture and guidance.
  G12:
    title: Bound section and chunk expansion before graph construction
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'Focused synthetic RSS 18,324 KiB; prior bytes preserved, library tests and lint passed. See audit G12 for limits.'
    depends_on: [G03]
    allowed_write_set: [src/store.rs, src/parse.rs, src/chunk.rs, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/project_architecture.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['CARGO_BUILD_JOBS=4 cargo test --locked --lib build_expansion', 'CARGO_BUILD_JOBS=4 cargo test --locked --lib', 'cargo fmt --check', 'CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings', 'git diff --check']
    expected_evidence: Synthetic heading-heavy, repeated path and many-block fixtures. Inject 8 records and 64 KiB artifact budget. Reject before graph when count or required record strings alone exceed budget, accepted fixtures reload, prior bytes intact. Record peak RSS via GNU time on the focused test executable, one thread, one run per version, 64 MiB ceiling for this fixture only. No capacity claim.
    rollback: Revert only G12 changes; keep G03 ID bounds.
  G13:
    title: Reconcile active status counts and check local references
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'Isolated candidate checkout: five strict documentation checks pass, unchanged proposal included. Live index not staged.'
    decision: Include the accounting-memory proposal unchanged in the isolated candidate checkout. No implementation approval or staging in the live repository.
    depends_on: []
    allowed_write_set: [README.md, .memory-bank/ADR_ONTODOC_SERVICE.md, .memory-bank/project_pending-tasks.md, .memory-bank/MEMORY.md, tests/test_active_docs.py, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['python3 -B -m unittest discover -s tests -p test_active_docs.py', 'git diff --check']
    expected_evidence: Check refs and YAML counts independently; retain local proposal and all historical audits. Clean checkout and licence gates remain separate.
    rollback: Revert only status corrections, checks and public link updates.
  G18:
    title: Retain evidence gates for all four deferred families
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'All four deferrals and source links checked. No feature or experiment opened.'
    depends_on: []
    allowed_write_set: [docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['python3 -B (review IDs, family and source link check)', 'git diff --check']
    expected_evidence: Four retained reasons, observable reopening gates, no implementation authority.
    rollback: Remove only this register; retain the dated review.
  G11:
    title: Local support, independent readiness and recovery
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'G11 audit: real socket refusal, independent CLI, recovery and rollback passed. No ingress claim.'
    depends_on: [G01, G06]
    allowed_write_set: [README.md, docs/DEPLOYMENT.md, tests/http.rs, tests/test_active_docs.py, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/project_pending-tasks.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['python3 -B -m unittest discover -s tests -p test_active_docs.py', 'CARGO_BUILD_JOBS=4 cargo test --locked --offline --test http recovery_after_refusal', 'CARGO_BUILD_JOBS=4 cargo test --locked --offline --test http --test mcp', 'cargo fmt --check', 'CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings', 'git diff --check']
    expected_evidence: Local-only guidance, warm snapshot versus independent load, cold five-tool refusal, sibling isolation, quarantine, CLI rebuild and rollback retaining both generations.
    rollback: Remove G11 guidance and controls only. Never expose a public listener.
  G17:
    title: Deterministic evidence contract on existing tools
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'G17 audit: seven client checks and five stdio observations. Client guidance, not server enforcement.'
    depends_on: [G06, G07, G08, G11]
    allowed_write_set: [README.md, docs/CLIENT_EVIDENCE.md, tests/test_client_evidence.py, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/project_pending-tasks.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['CARGO_BUILD_JOBS=4 cargo build --locked --offline', 'python3 -B -m unittest discover -s tests -p test_client_evidence.py', 'python3 -B -m unittest discover -s tests -p test_active_docs.py', 'git diff --check']
    expected_evidence: Synthetic support, insufficient text, contradiction, changed versions, retry and aggregate work limits. No model or new API.
    rollback: Remove only new guidance and fixtures.
  G10:
    title: Local capacity acceptance on synthetic corpora
    status: DONE
    dod_status: failed
    closeout:
      main_session_evidence:
        validation_summary: 'Measurement completed, acceptance FAILED. B16 recovery refused in every repeat. See audit_session-2026-12-19-capacity.md and the separate admission control.'
    decision: '2026-12-20: owner approved a test-only extension in src/mcp.rs and local G15 then G09 after measurement, even though B16 failed. No production changes or capacity claim.'
    depends_on: [G11, G17]
    allowed_write_set: [docs/CAPACITY.md, scripts/capacity.py, tests/test_capacity.py, src/mcp.rs, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/project_pending-tasks.md, .memory-bank/audit_session-2026-12-19-gaps.md, .memory-bank/audit_session-2026-12-19-capacity.md]
    required_validation: ['python3 -B -m unittest discover -s tests -p test_capacity.py', 'CARGO_BUILD_JOBS=4 cargo build --release --locked --offline', 'python3 -B scripts/capacity.py --run', 'git diff --check']
    expected_evidence: Pin workload before timing. Account for all 61,200 planned warm requests, failures and unsent work. Separate cold, reload, refusal, cancellation, contention, RSS and recovery controls.
    rollback: Stop local fixture processes and remove only disposable fixtures. Do not tune admission or freshness.
  G15:
    title: Descriptive GR-5 protocol and synthetic checks only
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'Three synthetic tests passed; protocol proposed only. No payload access. See audit_session-2026-12-19-gaps.md.'
    depends_on: [G10]
    allowed_write_set: [docs/GRAPHRAG_REVIEW_PLAN.md, tests/gr5_synthetic.rs, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/project_pending-tasks.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['CARGO_BUILD_JOBS=4 cargo test --locked --offline --test gr5_synthetic', 'cargo fmt --check', 'CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings', 'git diff --check']
    expected_evidence: Synthetic stage, displacement and grade controls, uncertainty and stop rules. Separate approval before any data access.
    rollback: Remove only the new protocol and synthetic checks.
  G09:
    title: Prepare 0.2.0 offline candidate, not publication
    status: DONE
    dod_status: pass
    closeout:
      main_session_evidence:
        validation_summary: 'Local dirty-tree candidate only. Exact repack, rejection controls and temporary install, CLI, five stdio tools and rollback passed. No source or packaging release commit, publication or distribution authority. See audit_session-2026-12-19-gaps.md.'
    depends_on: [G02, G10, G15]
    allowed_write_set: [Cargo.toml, Cargo.lock, CHANGELOG.md, docs/RELEASE_0.2.0_PLAN.md, scripts/verify_candidate.py, tests/test_candidate.py, docs/GAP_REMEDIATION_PLAN.md, .memory-bank/project_plan-current.md, .memory-bank/project_pending-tasks.md, .memory-bank/audit_session-2026-12-19-gaps.md]
    required_validation: ['python3 -B -m unittest discover -s tests -p test_candidate.py', 'CARGO_BUILD_JOBS=4 cargo test --all-targets --locked --offline', 'cargo fmt --check', 'CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings', 'git diff --check']
    expected_evidence: Candidate-specific archive and offline rejection checks, CLI and five-tool smoke, rollback. No publication without authenticated checksum authority and confirmed private reporting channel.
    rollback: Withdraw local candidate only. Preserve historical verifier and release identities.
```

## Local follow-ups approved 2026-12-20

Separate from the dated gap inventory above. After L1 and the initial B16 hold, the owner approved the JSON checker first, then the narrow B16 accounting clarification, implementation and synthetic tests. One at a time. No publication, Git history changes, remote writes or evaluation payloads.

### L1 — README licence regression (DONE)

- allowed_write_set: `tests/test_package_licence.py`, this plan, `.memory-bank/project_plan-current.md`, `.memory-bank/project_pending-tasks.md`, `.memory-bank/audit_session-2026-12-20-followups.md`.
- expected_evidence: reject stale standalone and root MIT statements independently even with a correct header; preserve the historical MIT release and separate Apache snapshot. Test only, no upstream integration.
- required_validation: `python3 -B -m unittest discover -s tests -p test_package_licence.py -v`, isolated README mutations before/after, `python3 -B -m unittest discover -s tests -p test_active_docs.py`, `git diff --check`.
- rollback: remove only the L1 test additions and restore its task records.
- [Evidence](../.memory-bank/audit_session-2026-12-20-followups.md): ten mutation controls, two licence tests and six local documentation checks passed.

### JSON — strict capacity reply types (DONE)

- allowed_write_set: `scripts/capacity.py`, `tests/test_capacity.py`, this plan, `.memory-bank/project_plan-current.md`, `.memory-bank/project_pending-tasks.md`, `.memory-bank/audit_session-2026-12-20-followups.md`.
- expected_evidence: reject mistyped IDs, flags and nested body or structured values through the offer and verdict boundary; preserve valid replies, ordering rules and typed refusals. Do not change the workload or historical results.
- required_validation: focused `test_json_types` before/after, local status replay, `python3 -B -m unittest discover -s tests -p test_capacity.py -v` with release binary, `python3 -B -m unittest discover -s tests -p test_active_docs.py`, `git diff --check`.
- rollback: remove only the checker and regression delta and its status records.
- [Evidence](../.memory-bank/audit_session-2026-12-20-followups.md): eight red assertions now pass, including the 1,000-offer verdict boundary.

### B16 — bounded citation recovery (DONE)

- depends_on: L1, JSON. Charge actual SHA work; permit bounded, exact equality proofs only within one citation read. Preserve hash-based states, whole-batch work limits and original G10 target. No reclassification of a refusal or benchmark-specific shortcut.
- allowed_write_set: `src/cite.rs`, `tests/test_capacity.py`, this plan, `.memory-bank/ADR_ONTODOC_SERVICE.md`, `.memory-bank/MEMORY.md`, `.memory-bank/project_architecture.md`, `.memory-bank/project_plan-current.md`, `.memory-bank/project_pending-tasks.md`, `.memory-bank/audit_session-2026-12-20-followups.md`.
- expected_evidence: check the service contract first. For an implementation, synthetic changed, moved, duplicate, valid and exhausted cases; compare exact verdicts and refusal behaviour across the batch. No full capacity series or candidate repack.
- required_validation: for code changes, `CARGO_BUILD_JOBS=4 cargo test --locked --offline --lib cite::`, `CARGO_BUILD_JOBS=4 cargo build --release --locked --offline`, `python3 -B -m unittest discover -s tests -p test_capacity.py -v`, `cargo fmt --check`, `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings`. Always `python3 -B -m unittest discover -s tests -p test_active_docs.py` and `git diff --check`.
- rollback: remove only the B16 delta and disposable fixtures; preserve G10 results and the offline candidate.
- [Evidence](../.memory-bank/audit_session-2026-12-20-followups.md): the modified B16 span now returns `stale` on CLI, stdio and HTTP. Oversized files and exhausted batches still refuse. This closes the recovery fix, not G10 acceptance.

## Offline follow-ups approved 2026-12-20

Separate from G09 and the historical inventory. Owner selected tasks 1 and 2, in order. No publication, commits, live installation, evaluation or capacity series.

### Verifier — typed CLI and stdio evidence (DONE)

- allowed_write_set: `scripts/verify_candidate.py`, `tests/test_candidate.py`, this plan, `.memory-bank/project_plan-current.md`, `.memory-bank/project_pending-tasks.md`, `.memory-bank/audit_session-2026-12-20-followups.md`.
- expected_evidence: reject all eight CLI and four stdio substitutions at their own boundaries. Preserve valid text-only results, optional matching structured content, object key reordering and rollback.
- required_validation: `python3 -B -m unittest discover -s tests -p test_candidate.py -k CandidateEvidenceTests -v` red then green; `python3 -B -m unittest discover -s tests -p test_active_docs.py`, `git diff --check`.
- rollback: revert only this verifier and test delta. No packaging in this step.
- [Evidence](../.memory-bank/audit_session-2026-12-20-followups.md#candidate-verifier): all 12 malformed substitutions refused, valid control accepted.

### Refresh — local 0.2.0 rehearsal (DONE)

- depends_on: Verifier. Preserve `target/release/ontodoc-0.2.0-offline/` byte for byte.
- allowed_write_set: this plan, `.memory-bank/project_plan-current.md`, `.memory-bank/project_pending-tasks.md`, `.memory-bank/audit_session-2026-12-20-followups.md`, local Cargo outputs, private scratch and new `target/release/ontodoc-0.2.0-refresh/` only.
- required_validation: [offline recipe](RELEASE_0.2.0_PLAN.md) including the remapped build, candidate tests, two packs, comparisons and both verification commands; G09 gates above; `python3 -B -m unittest discover -s tests -p test_active_docs.py`, `git diff --check`.
- expected_evidence: record new source, packaging, binary, archive and receipt identities; verify bytes before isolated CLI/five-tool smoke and rollback with the prior executable. Compare historical pins afterwards.
- rollback: withdraw only new output on failure. Do not relabel old artifacts or change the historical G10 outcome.
- [Evidence and local pin](../.memory-bank/audit_session-2026-12-20-followups.md#offline-refresh): both packages matched, verified smoke and rollback passed. Previous G09 output unchanged. Not a release.

## What the evidence covers

2026-12-21 owner decision for 0.2.0: the [publication recipe](RELEASE_0.2.0_PLAN.md#publish) supersedes the two publication gates recorded in the historical G09 card. A separate checksum authority and a configured private reporting channel are not required. Keep the clean-commit package checks, local receipt pin, smoke and rollback. This does not reopen G09 or change any other card.

- Local follow-up complete: [G09 rehearsal](RELEASE_0.2.0_PLAN.md), [G15 proposal](GRAPHRAG_REVIEW_PLAN.md#gr-5-descriptive-protocol-proposal-g15-2026-12-20) and the [original G10 measurement](../.memory-bank/audit_session-2026-12-19-capacity.md), which failed. The separately approved [post-fix G10 rerun](../.memory-bank/audit_session-2026-12-21-g10-revalidation.md) passed on its pinned local build and workload. The original task record is unchanged.
- Implemented: publication binding (G01), prospective licence metadata (G02), ID admission (G03), wire fallback (G04), installer correction (G05), early expansion bounds (G12). G06 documents the existing citation-only contract; it adds no scan.
- Measured only on synthetic fixtures: G07 visible support, G08 section projection and G12 process RSS. These establish neither retrieval quality nor sustained capacity.
- Documentation: G13 checks active references in the candidate checkout. The accounting ADR is a proposal, not an accepted feature. G18 records deferrals, not implementation.
- Owner approved the follow-up order G11 → G17 → G10 → G15 → G09. Cards authorize local work only. No publication, shared deployment, model download, evaluation payload access or ranking change. Historical evidence remains dated.

## Decision and follow-up queue

The following are holds, not executable cards. Add a scoped card only when the gate clears.

| Gap | Required before work resumes |
|---|---|
| G14 | Deferred by owner: no study this cycle. Reopen for a specified user outcome, fresh human judgments, powered design and new custody only. The prior attempt is consumed. |
| G16 | Parked by owner: HY-2/HY-3 remain blocked in the [hybrid tracker](HYBRID_RETRIEVAL_PLAN.md). Stage 0 measured a ceiling, not a routing rule; subsequent research missed the thresholds. Require a demonstrated lexical limitation, decisions 5/6/9 and offline assets/caps; comparison also needs decision 4 and fresh reviewed queries and pooled labels. |

## G18 — retained deferrals

These are not feature approvals. Each reopening needs an approved card, an observable trigger and rollback. See the [dated review](ONTODOC_GAP_REVIEW_2026-12-19.md) for the original evidence.

- Graph and pagination: historical neighbour overflows do not establish client loss. Require measured cost, lost evidence or calibrated incremental unique edges, then schema and contract review. [GraphRAG review](GRAPHRAG_REVIEW_PLAN.md)
- Tokenization and ranking: no approved new ranking arm. Require a reproducible miss with citable support, fresh evaluation budget and preregistration. [Tokenizer proposal](TOKENIZER_ARM_PROPOSAL.md)
- CLI and related controls: no established need for added output, range or traversal options. Require a named client or operator problem and complete work and wire bounds. [Candidate deferrals](DONOR_CANDIDATES_PLAN.md)
- Search stage extraction: no demonstrated maintenance benefit. Require a concrete maintenance problem and byte-pinned behavioural controls for ties, graph-only results and abstention. [Refactoring plan](REFACTORING_PLAN.md)
