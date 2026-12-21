# OntoDoc: what shipped, what failed, and what to do next

Review date: 2026-12-19 · `main` at `042ed7561afdc347ada0219ae0d3f38d8ac91a48` · installed `ontodoc 0.1.2`

**Recommendation: hold the next distribution from this tree.** Resolve the wrong-corpus write and the licence conflict first. Keep lexical retrieval as the default. The immediate user problem is whether a result can be read, attributed to the right source and verified, not whether another ranking mode exists.

This is a review and proposed backlog, not an accepted ADR, a new authoritative tracker or permission to implement. Priorities are recommendations. No assignments or deadlines were supplied. Paths and line numbers refer to the reviewed checkout. “Reproduced” means a temporary synthetic fixture on the installed binary or installer; “historical” means a recorded result, not a fresh run. The review did not reopen evaluation data.

## What the plans actually delivered

The [implementation plan](../.memory-bank/ONTODOC_IMPLEMENTATION_PLAN.md) aimed to deliver both a service and evidence of retrieval improvements. The five-tool service shipped. The evidence supports a much narrower claim. The [service ADR](../.memory-bank/ADR_ONTODOC_SERVICE.md) governs conflicts, not the number of completed cards.

| Tracker group | DONE | BLOCKED | What closure means |
|---|---:|---:|---|
| Core implementation | 74 | 0 | Includes repairs, evaluation and a local-only 0.1.0 disposition, not public 0.1.0 publication. |
| [Donor adoption](DONOR_ADOPTION_PLAN.md), [candidates](DONOR_CANDIDATES_PLAN.md), [review](DONOR_REVIEW_PLAN.md) | 10 | 0 | Selected changes and investigations, not adoption of every candidate. |
| [GraphRAG references](GRAPHRAG_REFERENCES_PLAN.md), [review](GRAPHRAG_REVIEW_PLAN.md) | 6 | 0 | Neighbour citations and typed endpoints; GR-5 diagnosis still needs approval. |
| [OntoIndex ideas](ONTOINDEX_IDEAS_PLAN.md), [refactoring](REFACTORING_PLAN.md) | 12 | 0 | Invariants, census, capacity observations and selected cleanup; no capacity verdict. |
| [Stdio auto-index](STDIO_AUTO_INDEX_PLAN.md), [search response](SEARCH_RESPONSE_PLAN.md) | 10 | 0 | Shipped behaviour and probes; see G01 and G04 for counterexamples. |
| [0.1.2 release](RELEASE_0.1.2_PLAN.md), [public distribution](PUBLIC_RELEASE_PLAN.md) | 2 | 0 | Versioned release and later public packaging are separate events. |
| [Retrieval research](RETRIEVAL_RESEARCH_PLAN.md) | 6 | 0 | RR-2 and RR-3 closed as **not opened** after failed gates. No new ranking arm ran. |
| [Hybrid](HYBRID_RETRIEVAL_PLAN.md) | 2 | 2 | Stage 0 and isolated helpers, not production hybrid retrieval. HY-2 and HY-3 remain blocked. |
| **Total** | **122** | **2** | **124 distinct cards; no active next task.** |

I parsed the YAML in the core plan and tracked `docs/*PLAN.md`: 13 closed trackers, one blocked tracker and one [historical narrative](RELEASE_0.1.0_PLAN.md) without a tracker. No duplicate cross-plan IDs, unresolved within-plan dependencies, DONE-on-blocked dependencies or missing DONE pass markers/validation summaries surfaced. This checks the records, not the sufficiency of every historical test. An empty queue does not mean the service has no outstanding defects.

## What was done well

- **Reproducibility was tested beyond IDs.** In two fresh synthetic comparisons, initial build and post-edit refresh, stdio auto-index and explicit CLI indexing in different roots with different mtimes produced equal generation IDs and equal SHA-256 digests for both `index.json` and `meta.json`. Keep the broader regression at `src/store.rs:3184` and publication failure tests. This positive result does not cover pathname replacement.
- **The service boundary is small.** The same five tools run over stdio and loopback HTTP. Corpus slots are separate, work permits are acquired before blocking work and held by the worker, and HTTP does not index. Keep this design rather than adding a second ranker or authentication stack. See `src/mcp.rs:455-529,713-763` and the [architecture](../.memory-bank/project_architecture.md).
- **The response design usually preserves evidence.** Withheld hit text, a truncated list, a stale snapshot and a failed citation check are distinct outcomes. Larger responses can shed the duplicate structured copy without losing text. G04 shows where that selection happens too early.
- **The research team stopped when its gates failed.** It preserved the one consumed attempt, disclosed withdrawals and did not promote graph, hierarchy or abstention. The [research audit](../.memory-bank/audit_session-2026-11-16-retrieval-research.md) records why the next arms did not run. That is a successful decision, not a missing implementation.
- **Release records distinguish source, binary and archive.** The [public audit](../.memory-bank/audit_session-2026-11-17-public-release.md) records anonymous installation and smoke checks, separate from the [release build](../.memory-bank/audit_session-2026-11-17-release-012.md). The root Cargo workspace excludes the donor snapshot. Neither property prevents later documentation or licensing drift.

## Worst failures: proposed release gates

P0 means stop the affected use or distribution pending resolution. P1 means address before the next release or before making the indicated claim. Each numbered item is a proposed task with an owner area and a test for closure. A conflict with the ADR requires explicit resolution before implementation.

### G01 · P0 · Keep builds and publication in the same corpus

**Reproduced, stdio `serve --auto-index`.** Start on temporary `docs/a.md` containing `original`, initialize MCP and call `status`. Rename `docs` to `moved`, create a new `docs` with a different `a.md` containing `replacement`, and explicitly index the replacement. Edit the moved original to contain `updated`. Call `status` on the still-running server. Check both stores from outside the server, not just its return code.

| Observation | Auto-index enabled | Control: plain `serve` after explicit initial index |
|---|---|---|
| Live status | JSON-RPC `-32603`, `data.error=io` | Original generation, `fresh=false` |
| Replacement `CURRENT` | Changed from `7cf5ee39…` to `7ff0302b…` | Unchanged |
| Replacement search hits: `updated` / `replacement` | 1 / 0 | 0 / 1 |
| Moved original `CURRENT` | Unchanged | Unchanged |

This is a wrong-store write despite a failed request, not simply a stale reply. `src/mcp.rs:385-393,498-524` calls `App::index`. `src/cli.rs:838-869` builds and reloads through the retained `RootedCorpus` but constructs the publishing store from the original pathname. `src/store.rs:746-779` creates the namespace and locks under `self.dir`. Once the pathname names a different directory, those operations can refer to different corpora. This probe does not establish a write by HTTP or a race in a short-lived CLI process.

**OntoIndex follow-up: where the error can occur after the write.** The `odoc` call graph connects `AutoIndex.rebuild` → `App.index` → `Store.publish` → `Store.publish_inner`. The read path goes through `App.load_index_for` → `Store.load_id_rooted` → `rooted_store_file`. Source inspection connects the two: after a rebuild returns an ID, `src/mcp.rs:520` immediately reloads it. The writer has already renamed `CURRENT.tmp` to `CURRENT` under `self.dir` (`src/store.rs:874-887`), while the reload looks for metadata and index bytes under the retained root (`src/cli.rs:865-869`, `src/store.rs:938-959`). A successful commit in the replacement directory followed by a failed reload in the original therefore explains the observed error. The regression must check the commit and reload separately.

**Interim operating rule:** stop the auto-index server before moving or replacing its root; prefer explicit indexing with the writer stopped during swaps. If a swap already occurred, check both generations and search results against their respective sources before serving them. An error is not proof of rollback.

**Task — corpus/store/CLI/MCP:** bind namespace creation, lock, temp files, rename, pointer, maintenance and reload to one retained directory authority, or refuse before any unintended mutation. A one-time pathname comparison alone is insufficient. **Accept when** a deterministic rename/replacement test covers missing and existing stores, explicit indexing and auto-refresh, including replacement during publication. Inspect both roots' `CURRENT`, `HISTORY`, inventory and searchable bytes; the unrelated root must never change. Verify plain stdio and HTTP remain non-writers, and preserve lock, recovery and canonical-byte tests.

### G02 · P0 · Resolve source licence and snapshot provenance before distribution

**Verified in Git and local files.** `LICENSE:1-2` is GNU AGPL v3 while `Cargo.toml:6`, `README.md:3,337-342` and the [public decision](../.memory-bank/audit_session-2026-11-17-public-release.md) say MIT for the standalone package. `git diff --name-status v0.1.2 HEAD -- LICENSE LICENSE-APACHE NOTICE README.md` shows a changed `LICENSE`, deleted `LICENSE-APACHE` and changed README. Under the documented path mapping, 197 of 198 `COPY_MANIFEST.json` entries match. Only `LICENSE-APACHE` is missing. The tag's copy matches `COPY_MANIFEST.json:8-10` byte hash `d17f227e4df5da1600391338865ce0f3055211760a36688f816941d58232d8dc`.

**Task — repository owner/release:** establish and record the intended standalone terms; reconcile the root file, metadata, README and distribution notices accordingly. Restore the separately attributed snapshot licence from verified bytes without editing the snapshot, its manifest or historical tags. **Accept when** a clean checkout and candidate archive pass the applicable licence/notice checks, all 198 source entries match, and package metadata agrees with the recorded decision. This is a consistency finding, not a legal determination or a claim that the published archive changed.

### G03 · P1 · Make every published identifier usable

**Reproduced, CLI.** Index `a.md` with a single repeated-ASCII heading and a searchable paragraph. For a returned hit, pass the section ID and chunk ID to `read`, the chunk ID to `related`, and the citation to `verify`.

| Heading bytes | Section / chunk ID bytes | Read section | Read chunk | Related | Verify |
|---:|---:|---|---|---|---|
| 16,377 | 16,382 / 16,384 | OK | OK | OK | OK |
| 16,378 | 16,383 / 16,385 | OK | cap | cap | OK |
| 16,384 | 16,389 / 16,391 | cap | cap | cap | OK |

All three indexed successfully. `cap` means exit 1, `cap_exceeded`. `src/store.rs:478-502` checks heading bytes, not the complete derived IDs. The path, delimiters and ordinal add bytes (`src/chunk.rs:36-44`); `src/cli.rs:29,991,1039` limits IDs to 16 KiB. A valid citation is insufficient to guarantee navigation.

**Task — store/CLI:** enforce the full round-trip invariant before publication; prefer a typed refusal over silently shortening stable IDs. Decide how existing affected generations are handled. **Accept when** exact-limit, over-limit, nested, repeated, empty-slug, long-path, multibyte and multi-digit ordinal fixtures either round-trip on CLI and both MCP transports or fail without changing the prior pointer. Identity/schema changes require separate review.

### G04 · P1 · Apply response fallback to the complete wire message

**Reproduced on both transports; conflicts with ADR revision 21, item 8.** Explicitly index `a.md` containing `# Starter`, a blank line, N ASCII `x` characters and a final newline. Send `tools/call` → `read` for `a.md#starter` with JSON-RPC ID `9`. Measure bytes before decoding. HTTP returned status 200 even for the JSON-RPC error.

| N | Stdio frame bytes | HTTP body bytes | Result |
|---:|---:|---:|---|
| 64,900 | 130,885 | 130,884 | Both copies, 64,911 text characters |
| 65,000 | 125 | 124 | `cap_exceeded`, no result |
| 65,100 | 65,702 | 65,701 | Text only, 65,111 text characters |

The larger request succeeds where the smaller one fails. `src/mcp.rs:252-270` sizes `CallToolResult`, then `src/mcp.rs:310-325` and `src/http.rs:186-203` enforce the final bound after adding the envelope. They can refuse a result that would fit with the duplicate removed. The bound held; the fallback promise did not.

**Task — MCP/HTTP:** reconcile the final-envelope decision with the ADR on both transports. **Accept when** a sweep around the transition, including escaped text, multibyte characters and different legal request IDs, preserves the exact ID and full text whenever text alone fits. Assert complete frames including delimiter, HTTP bodies and errors stay within 128 KiB. Retain explicit truncation or typed refusal only when necessary. Cover all five tool shapes, not only `read`.

### G05 · P1 · Do not report a non-executable installation as successful

**Reproduced using `tests/test_install.py:15-74` with local download fixtures.** Install, change only the destination mode to `0644`, then reinstall the same bytes. Exit 0, “already installed”, mode still `0644`, executable check false. `install.sh:86-94` tests the temporary binary but treats destination byte equality as sufficient. All ten existing installer tests passed.

**Task — installer:** safely replace the unusable destination or refuse with a clear error; do not change a symlink target's permissions. **Accept when** successful reinstall yields an executable destination reporting the requested version, genuine idempotence creates no backup, and non-executable, symlink, backup, failed upgrade and cleanup cases pass offline.

## What was forgotten or left ambiguous

These are contract decisions, missing evidence or deferred work. They are not all implementation bugs. P2 means resolve before extending the affected capability. P3 means keep deferred unless its stated trigger is met.

### G06 · P1 · Separate citation validity, corpus freshness and skip diagnostics

**ADR decision needed.** Item 9 (`.memory-bank/ADR_ONTODOC_SERVICE.md:252-258`) says every response reports freshness. `src/cli.rs:1125-1157` returns only `results` and `truncated` for `verify`. Adding an unrelated document produced `status.fresh=false` while the unchanged citation was `valid`; after explicit reindex that old citation was refused as `generation_unavailable`. Those states are compatible. Missing corpus freshness is the disputed contract, not the valid citation.

Separately, adding invalid UTF-8 `other.md` left auto-index `fresh=true`, zero skips and the same generation. Explicit indexing changed the generation and recorded one `not_utf8` skip. Freshness compares admitted paths and hashes; it is not a live census of excluded files. See `src/store.rs:644-686,3184-3214`.

**Task — ADR/CLI/MCP:** decide whether `verify` is an explicit exception or must report separately budgeted corpus freshness. Document when skip counts refresh and how to recover from generation changes. **Accept when** a CLI/stdio/HTTP matrix covers unrelated edits, changed cited bytes, skip-only changes, admission changes, old citations and auto-refresh. Never infer corpus freshness from a valid span or weaken hash checks.

### G07 · P1 · Test whether the client can actually see the supporting passage

**Reproduced limitation.** An indivisible paragraph with the query term beyond byte 65,536 was discoverable, but search returned `tier=null` and `read` returned a truncated prefix without the term. In a separate parent/child fixture the parent's L1 overview included the child's sentence; the parent chunk span did not. Both the parent and child citations verified against their own bytes. `src/chunk.rs:25-48`, `src/cli.rs:993-1024`, `src/tiers.rs` and `src/cite.rs` explain why search, summary and span can differ.

**Task — client evidence contract:** add synthetic answer-support cases for late matches, large code blocks, tables, child-only statements, truncated text and moved citations. **Accept when** the client can identify supporting visible bytes or explicitly report insufficient evidence. Document current limits now; require measured need and ADR approval before adding continuation, range fields or a new response shape. A byte-valid citation is not proof of a claim.

### G08 · P1 · Distinguish the benchmark from the default tool experience

**Reproduced unit mismatch, not a scoring bug.** Put twelve separate paragraphs of `needle ` repeated 150 times under `a.md#alpha`, and one weaker paragraph containing `needle ` followed by `plain ` repeated 150 times under `b.md#beta`. Query `needle`. Default search returned ten chunks from one section; `--top-k 50` returned thirteen chunks from two sections. `src/cli.rs:280-282` defaults to ten; `src/eval/run.rs:30-32,1581-1617` selects up to ten distinct sections from fifty chunks. The latter is not what the first ten hits show.

**Task — evaluation/client:** publish the distinction and freeze a synthetic fixture comparing raw hits, distinct sections, visible support and verification within a fixed call/byte budget. **Accept when** both projections are reported separately and differences can be reproduced without real labels. Require a new approved design for any client outcome study or diversification experiment. Do not recalculate historical scores or change ranking by implication.

### G09 · P1 · Make the next release reproducible from tracked materials

**Coverage gap.** `scripts/verify_release.py:1-60` pins the original 0.1.0 candidate, binary and archive. Its passing tests are not a 0.1.2 package check. The public audit distinguishes packaging from the release tag. No tracked `.github/workflows/*` or root `SECURITY*` file appeared in the inventory; this does not exclude external automation or reporting channels.

**Task — release, after G02:** keep the historical verifier intact. Provide a version-specific recipe and independent check for source commit, packaging commit, binary digest, archive contents, notices and install path. Record the trust source for checksums and a private reporting route. **Accept when** a second operator can validate an offline candidate on the supported Linux target, detect mixed-version files, missing notices and altered binaries, run CLI/five-tool smoke and restore the previous executable. Distinguish deterministic repacking from an independently reproducible compiler build. No upload is required.

### G10 · P1 · Set a capacity target before claiming multi-user readiness

**Historical evidence only.** The [OI-3 audit](../.memory-bank/audit_session-2026-11-14-ontoindex-ideas-capacity.md) measured E50 sequential search p95 of 305.015 ms over 20 requests. One batch of four searches produced two successes and two `busy` results. That is consistent with admission limits, not a sustained-load verdict. The binary predated OI-1's additional validation. There was no agreed latency target.

**Task — operations/performance:** first agree supported corpus profiles, workload mix, p95/p99, busy/error rates, memory and recovery objectives. Then measure cold load, warm requests, current-byte verification, reload, stale refresh, cancellation and repeated multi-corpus contention against an identified build. **Accept when** a repeatable synthetic report includes rejected work and peak RSS, separates success from refusal, and states pass/fail for each predeclared target. Retain four global and two per-corpus work permits unless the ADR changes.

### G11 · P1 · Validate the deployment boundary and recovery procedure

**Not demonstrated by loopback tests.** [Deployment](DEPLOYMENT.md), [smoke probe](SMOKE_PROBE.md) and [pending tasks](../.memory-bank/project_pending-tasks.md) distinguish the listener from an authenticated TLS ingress. The example is not evidence of an installed, tested deployment.

**Task — operator, before shared exposure:** use an approved isolated staging deployment with synthetic corpora, or explicitly limit the support claim to loopback. **Accept when** the staging record covers authenticated access, refusal without authentication, Host/Origin handling, encoded folder routing, request limits, log privacy, disconnects, stale reloads and recovery from a refused generation. Demonstrate rollback without deleting unrelated generations. Keep authentication outside OntoDoc, indexing outside HTTP, and all exposed corpora readable by all admitted users.

### G12 · P2 · Prove build-time bounds as well as load-time bounds

**Source concern, not a measured failure.** `src/store.rs:457-502` collects parsed sections/chunks before aggregate chunk rejection; `src/store.rs:1565-1592` checks collection lengths during load. A source-byte cap alone does not quantify intermediate expansion or prove build/load symmetry.

**Task — store/parser:** use small injected limits and deterministic heading-heavy, repeated-path and many-block fixtures. **Accept when** every accepted fixture reloads, excessive expansion stops within a declared work/memory budget before publication, and prior artifacts and pointer remain intact. Record peak allocation/RSS and the first rejection phase. Change allocation strategy only if the evidence warrants it.

### G13 · P2 · Make the status documents agree with the deliverables

**Verified drift.** The service ADR revision history at line 4 says auto-index is unimplemented; AI-1 and running code contradict that status. `.memory-bank/MEMORY.md` and `.memory-bank/project_pending-tasks.md:16` say five refactoring cards, but revision 3 has seven. README line 323 links an intentionally ignored local report; line 339 links the missing snapshot licence. A local memory entry points to untracked `ADR_ONTODOC_ACCOUNTANT_IDEAS.md`; it is not part of HEAD. Historical 0.1.0 destination questions are not current 0.1.2 blockers.

**Task — documentation/plan owners:** separate current state from dated records; add a tracked-link check and a tracker consistency check. Link the [aggregate companion](EVALUATION_0.1.0.md), not raw data. Resolve the local proposal's publication status with its author, independently of accepting its ideas. **Accept when** a clean checkout has valid active references and matching counts, an explicit implemented/measured/not-opened/deferred disposition for each claim, and unchanged historical evidence. Coordinate the licence link with G02. Do not overwrite local edits.

## Research decisions: what not to build yet

The [complete historical results](EVALUATION_0.1.0.md) belong to original candidate `cc116c44a4d7f854bc19c6a4b40d75098a437268`, not to the corrected build or 0.1.2. These are the reported pooled results, not a new evaluation. Intervals are 95% paired bootstrap except H3 (Wilson); the companion includes all per-corpus contrasts.

| Outcome | Historical result | Interpretation |
|---|---|---|
| H1, B1 vs B0 nDCG@10 | +0.719047 [0.685364, 0.752125] | Sanity pass only: exact-substring B0 returned nothing. |
| H2, B2 vs B1 | +0.032912 [0.016128, 0.049996] | Exploratory, graph weight 0.5, not the optional default 0.3. |
| H5, B3 vs B1 | +0.032709 [0.012113, 0.053406] | Exploratory; OntoIndex alone +0.009950 [−0.022846, 0.042940]. |
| H3, correct / false abstention | 42/55 [0.636516, 0.856333] / 13/165 [0.046620, 0.130123] | Descriptive; abstention stays off. |
| H4, citations | Fixture and smoke evidence; no benchmark-wide interval | No end-to-end claim-support estimate. |
| E1, multi-hop B2, n=37 | Recall +0.049710 [0.000739, 0.100323]; MRR +0.003604 [−0.045946, 0.048649] | Exploratory. |
| E1, conceptual B3, n=56 | Recall +0.086497 [0.039911, 0.135848]; MRR +0.023661 [−0.011012, 0.061607] | Exploratory. |

The labels were model-judged. Twelve unanswered queries were withdrawn before measurement after pooled extension; this raises absolute scores and may change split comparisons. Held-out stage attribution was unavailable by a one-experiment exception. There was no confirmatory Holm decision for H2/H5. Positive pooled intervals do not establish that the released system improves agent answers.

### G14 · P2 · Decide whether a new confirmatory study is worth funding

**Task — evaluation owner, gated by G08 and a new authorization:** specify the user outcome, competitive baseline, representative corpora, fresh reviewed queries, human section judgments, provenance, withdrawal policy and power before data collection. **Accept when** an approved registration or explicit no-study decision exists. Any future run needs isolated dev inputs, qrels self-check, leakage checks, byte-reproducible pools, frozen clean commit/binary, new custody, full reporting and a tested attribution path. Preserve the consumed attempt and registration. No reuse, retry, relabeling or tuning on the old test split.

### G15 · P2 · Diagnose ranking losses before proposing a new ranker

**Historical leads, not fixes.** The [donor ADR](ADR_DONOR_ADOPTION.md) records 32 B3 displacements across 24 dev queries despite 62 recoveries. The [research audit](../.memory-bank/audit_session-2026-11-16-retrieval-research.md) attributes +0.2441 of +0.2753 oracle headroom to depth misses, not an achieved gain. Best descriptor share 0.333 missed 0.50; surface form 0.000 missed 0.25; no-shared-term share 0.048 missed 0.50. `src/eval/sweep.rs:235-251,300-355,824-860` also shows why `lexical_miss` need not mean zero vocabulary overlap and a parent boundary miss can involve descendant text.

**Task — evaluation/graph:** first define synthetic stage checks and obtain approval for the [GR-5 descriptive protocol](GRAPHRAG_REVIEW_PLAN.md) before dev payload access. **Accept when** a protocol distinguishes candidate depth, section projection, vocabulary, sibling displacement, grade/rank losses, recoveries and unjudged replacements, with a stop rule and uncertainty. No automatic majority rule, retrospective threshold change, RRF adoption or reopening RR-2/RR-3.

### G16 · P2 · Keep HY-2 and HY-3 blocked until their own gates clear

**Task — owner decision, not a duplicate implementation plan.** Reconcile stage 0's earlier motivation with G15's later failed routing signal. Either park the [hybrid plan](HYBRID_RETRIEVAL_PLAN.md) explicitly or record why a new target justifies it. HY-2 needs decisions 5/6/9, model, tokenizer, embedding tool, licences, caps and artifact location. HY-3 depends on HY-2, decision 4, fresh reviewed queries and pooled labels. The cross-language stratum was withdrawn; it is not an implicit deliverable.

**Accept when** each blocker has evidence or a recorded hold. If separately authorized, require a hash-bound offline bundle and dev-only X-BM25/X-DENSE/X-HYBRID comparison, including `k=10,60`, displacement, uncertainty and funding limits. Stop at nonpositive dev difference or unaffordable sample. Existing dense helpers are not a production feature. No download, schema change or default promotion follows.

### G17 · P2 · Decide what the consuming agent must prove

**Task — client/ADR owners, after G06–G08:** consolidate the [agentic proposal](../.memory-bank/ADR_ONTODOC_AGENTIC_RETRIEVAL.md), [diagnostics proposal](../.memory-bank/ADR_ONTODOC_EVIDENCE_DIAGNOSTICS.md) and the local accounting-memory idea as candidate requirements, not accepted features. Resolve the conflict over model-driven reformulation and reproducibility first. Prefer deterministic, bounded usage of the existing five tools as the control.

**Accept when** a synthetic scenario matrix specifies supporting spans, insufficient evidence, contradictory sources, version changes, retry limits and total calls/bytes/server work. Separate functional checks from any future measured agent comparison. Do not treat `unmatched_terms` as an abstention threshold, add persistent memory or tune on the prior agent questions.

### G18 · P3 · Keep optional changes tied to evidence

**Task — maintainers:** preserve these reopen conditions rather than scheduling a general rewrite. **Accept when** each family has a retained defer/reject reason or a separately approved card with an observable trigger and rollback.

| Family | Trigger before reopening | Source |
|---|---|---|
| Link rules, topology, link spans, permanent indexes, edge order and pagination | Calibrated incremental unique edges, demonstrated client loss or measured cost. Two Rust Book chunks exceeded the neighbour cap historically; this alone does not justify a new API. Schema/contract review first. | [Donor evidence](ADR_DONOR_ADOPTION.md), [GraphRAG review](GRAPHRAG_REVIEW_PLAN.md) |
| Tokenization, joined identifiers, stemming, heading weights, phrases, front matter | Named failure with citable source, fresh evaluation budget and preregistered arm. No graph-derived labels. | [Tokenizer proposal](TOKENIZER_ARM_PROPOSAL.md), [candidate deferrals](DONOR_CANDIDATES_PLAN.md), [OntoIndex deferrals](ONTOINDEX_IDEAS_PLAN.md) |
| CLI output, omitted counts, operator link reports, `related` filters/depth | Named operator or client need and complete response/work bounds. Continuation belongs to G07. | [Candidate deferrals](DONOR_CANDIDATES_PLAN.md), [OntoIndex deferrals](ONTOINDEX_IDEAS_PLAN.md) |
| Splitting search into stages | Measured maintenance need and a byte-pinned behavioural golden covering ties, graph-only candidates and thresholded abstention before extraction. | [Refactoring deferrals](REFACTORING_PLAN.md) |

## Recommended sequence and evidence for handoff

1. **Contain first:** G01 for operators; G02 for anyone preparing a release. Neither requires ranking work. Record owner decisions before any conflicting implementation.
2. **Restore round trips:** G03–G05; resolve G06, then G07–G08. These are observable with small synthetic fixtures. Pair release work G09 with the corrected licence record and G13 with clean-checkout validation.
3. **Set operational limits:** G10–G12 before broader deployment or performance claims. Do not trade away hash freshness, physical separation or permit ownership to improve a timing.
4. **Only then consider new claims:** G14–G18 are decision gates, not a mandate to fund every proposal. Keep existing blocked cards and closed experiments intact.

For each approved change, create one scoped card with its allowed files, failing regression, required commands, expected evidence and rollback. Recheck OntoIndex impact on the actual symbols. Run the focused owner tests first, then the relevant cross-boundary suites. For Rust changes require `cargo fmt --check`, `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings` and the card's tests. For a release candidate also run `CARGO_BUILD_JOBS=4 cargo test --all-targets --locked` and the offline release checks. These are future requirements, not fresh Rust results.

## OntoIndex and verification record

OntoIndex stale/degraded: committed provenance is unverified, working-tree bytes may be included and enrichment was unavailable; source inspection is authority.

The `odoc` indexed commit matched HEAD. I used concept queries, then exact UID context and upstream impact with tests at depth 3 on 18 targets. Example commands (exit 0):

```sh
ONTOINDEX_AUTO_REFRESH=0 ontoindex query 'automatic rebuild publish generation retained corpus root' -r odoc --read-mode committed --limit 5
ONTOINDEX_AUTO_REFRESH=0 ontoindex context 'Function:src/cli.rs:App.index' -r odoc --read-mode committed
ONTOINDEX_AUTO_REFRESH=0 ontoindex impact 'Function:src/store.rs:Store.publish' -r odoc --read-mode committed --include-tests --direction upstream --depth 3
```

| OntoIndex change risk | Targets (direct dependants including tests) | Review consequence |
|---|---|---|
| CRITICAL | `Store.publish` (36), `build_rooted` (1), `chunk_sections` (14) | Cover publication, reload, graph, identity and recovery together. |
| HIGH | `App.index` (15), `structured` (2), `rank_sections` (4), `SearchIndex.search` (7), `compare_freshness` (2) | Check CLI, both transports and evaluation consumers where applicable. |
| MEDIUM | `OntoDocServer.blocking` (5), `App.related` (5), `App.search` (6), `InstallTests.invoke` (10) | Check all handlers, shared work ownership and offline fixtures. |
| LOW | `AutoIndex.rebuild` (0), `bound_response` (2), `App.read` (1), `attribute_miss` (1), `App.verify_index` (1), HTTP `run` (2) | Do not infer safety from sparse edges. `src/mcp.rs:507,517` calls `rebuild` despite zero reported callers. |

For G01 I repeated context and upstream impact on `AutoIndex.rebuild`, `App.index` and `Store.publish` and expanded the trace to four more store methods. OntoIndex 3.2.3, generation `1797684491210-1162417-5e4o5e2qc8m`, reported `Store.publish_inner` HIGH (7 direct), `Store.load_id_rooted` HIGH (3), `Store.current_id_rooted` LOW (1) and `Store.lock` LOW (0). The last count misses `self.lock()` at `src/store.rs:771`; the lock file is opened by pathname at `src/store.rs:983-990`. Include it in G01 even though the graph omitted the edge.

Graph risk estimates the scope of a potential edit, **not** defect severity. No code was changed. The four pre-existing local changes were outside the review write scope.

| Fresh check | Result |
|---|---|
| `git diff --exit-code v0.1.2 HEAD -- src Cargo.lock Cargo.toml rust-toolchain.toml` | Exit 0. Runtime/build inputs matched the tag, not necessarily every release file. |
| `ontodoc --version` and `sha256sum "$(command -v ontodoc)"` | Exit 0; 0.1.2, `6487f1ca1622b41298ad98adff2bb9e8a2a76401b234c9f058d2ce97f6d61b67`. |
| `sh -n install.sh` | Exit 0. |
| `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests -p test_install.py` | Exit 0, 10 passed. G05 is an additional failing behaviour. |
| `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests -p test_verify_release.py` | Exit 0, 22 passed; historical verifier fixtures only. |
| Local YAML census, SHA-256 manifest comparison, tracked-link checks and synthetic CLI/stdio/loopback HTTP probes | Findings above. Successful probe execution is not a product pass. No external service or real collection was required. |

Not run: Rust compilation, full Rust tests, formatting, Clippy, public download or deployment, new benchmark, new capacity run or ranking experiment. No held-out payload, pinned corpus, custody record, release artifact or donor source was modified. This is a focused review, not certification of every branch or all historical receipts.
