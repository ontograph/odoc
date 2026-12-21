# ADR: Accounting-Memory Evidence Patterns For OntoDoc

Date: 2026-11-19
Revision: 2
Owner: OntoDoc maintainers
Requested by: user, "can we grab some ideas from that", following the OntoDoc and `accountant-llm-assistant` comparison.

## Status

Proposed.

Document how a client can tell which passage, if any, supports its answer. Reuse the existing five tools and their tests under Stage 0 of the [agentic retrieval ADR](ADR_ONTODOC_AGENTIC_RETRIEVAL.md). The accepted [service ADR](ADR_ONTODOC_SERVICE.md) remains authoritative. This proposal authorizes no implementation, plan change, evaluation or quality claim.

## Context

The comparison covered OntoDoc at OntoIndex commit `042ed7561afdc347ada0219ae0d3f38d8ac91a48` and a download of `serge3emskov/accountant-llm-assistant` from `main`. Commit `cdfb394566c92357367d7435037fddfe968e048e` identifies the local comparison copy only; the download had no Git metadata to establish an upstream revision. The OntoDoc graph reported that it could include working-tree bytes, so the comparison also used source inspection.

OntoDoc reads documentation from an immutable index generation. The accountant assistant maintains mutable company facts in SQLite. Three details explain what transfers:

- **When facts change.** In the donor's `src/acctltm/pipeline.py:429`, `ChatSession.say()` reads context, generates a reply and retains the turn in memory. `close()` synchronously runs extraction and applies updates. OntoDoc needs no conversation or write path for clients to report missing evidence.
- **What a check establishes.** The donor distinguishes missing, stale and conflicting facts. Its writer's evidence check, when given dialogue text, requires 50% fuzzy token coverage (`src/acctltm/memory.py:129`); its reply path retains model prose and can append warnings or clarifications (`src/acctltm/pipeline.py:407`). The useful pattern is naming what each check establishes. Those checks do not validate every returned claim.
- **What a scenario measures.** The donor's golden evaluator supplies reference extractions to the writer and then checks the facts available to later reads (`src/acctltm/evaluation.py:41`). OntoDoc can similarly test observable steps using its own synthetic documents. The donor scenarios supply no measurement of retrieval or answer quality.

The downloaded snapshot contains no `LICENSE`, `NOTICE` or `COPYING` file and `pyproject.toml` declares no licence. Under the repository's donor rules, it is an idea source only. No donor code, prompts, benchmark data, synthetic data or model output may be copied into OntoDoc.

## Options Considered

| Option | Benefit | Limitation | Disposition |
| --- | --- | --- | --- |
| Copy the accounting memory and section-state model | Rich conversational state and update semantics | Adds per-user mutable state, tenancy, domain policy and a new write service to a read-only documentation service | Rejected |
| Add a sixth diagnostic tool | A single place for coverage, conflict and unknown-state information | Duplicates existing owners, expands the MCP surface and needs a service-ADR amendment before design | Rejected for this proposal |
| Reuse existing tools and make their evidence states explicit to clients | No service boundary change; builds on citations, freshness, abstention and verification | The client still owns interpretation and answer generation | Proposed |
| Map examples to existing tests and add a regression only for an uncovered case | Gives clients a checkable example without a parallel test suite | Server responses cannot tell whether a client used the evidence correctly | Proposed under Stage 0 |
| Put accounting compliance rules in OntoDoc | Domain-specific checks near retrieval | Mixes a general documentation service with one application's legal and accounting policy | Rejected; belongs in a consuming domain layer |

## Proposed Decision

### Separate Semantic Work From Evidence Validation

Use L0/L1 search previews and graph neighbours for discovery. A search result always cites its ranked chunk, even when the preview includes an ancestor heading or a descendant sentence outside that chunk ([tier construction](../src/tiers.rs#L48), [citation selection](../src/cli.rs#L969)). For a material claim, read the chunk or section containing the supporting words, inspect the returned text in context, then verify the citation for **that passage**. A truncated read supplies only its visible prefix even when its citation covers the entire span. If the supporting words were withheld, leave the claim unresolved.

**Worked example.** In `guide.md`, start the “Plant” section with “Chassis overview.” and enough body text to exceed 160 bytes. Give it a child heading “Calibration” whose first sentence is “Tolerance equals seven units.” With this fixture, `search chassis --top-k 1 --budget-bytes 160` returns the child sentence in the parent's L1 preview. Reading the ranked parent chunk does not return it, yet verifying the parent citation returns `valid`. To cite the tolerance, read `guide.md#calibration`, locate the sentence in the returned text, and verify the child citation. Verification checks current file bytes; the client still decides whether those words support its answer.

### Declare Documentation Evidence Outcomes

Client guidance should use a small, explicit outcome vocabulary built from existing OntoDoc behavior. These outcomes are client state. They add no MCP field, tool, stored record or persistent memory.

| Outcome | Existing signal | Required interpretation |
| --- | --- | --- |
| No usable index | `no_index` error | Report that indexing is required. Document presence is unknown. |
| No hits in default lexical search | `results: []`, `abstained: null` | Without a threshold, eligible chunks can yield no lexical hit. Report that this search found no passage. |
| No lexical match with a threshold | `abstained: no_lexical_match` | No eligible chunk matched lexically. This alone says nothing about subject coverage. |
| No eligible chunks | `abstained: scope_empty` | No indexed chunk passed the path-prefix filter, or the generation has no chunks even without an explicit scope. |
| Hits withheld below threshold | `abstained: below_threshold` | The caller's optional cutoff withheld results. `abstention_score` is not a calibrated confidence probability. |
| Vocabulary absent from the index | `unmatched_terms` | Listed query tokens occur in no indexed chunk heading or text across the corpus. This ignores scope. An empty list does not imply an in-scope hit or an answer. |
| Corpus changed | `fresh: false` | An unrelated addition suffices; inspect the hit and its citation before drawing a conclusion about that passage. |
| Hit's file changed or disappeared | Result `stale: true` | The flag applies to the source path. Verification may still find the cited bytes unchanged. |
| Text or results incomplete | `tier: null`, `text_truncated: true`, `read.truncated`, `search.truncated`, or positive `related.omitted` | A null tier withholds text even when both truncation flags are false. A shortened preview or read exposes only the delivered text. An omitted hit or edge was not inspected. |

For example, put `saffron` only in `misc.md` and search for it with `scope: "guide.md"`, where `guide.md` has indexed chunks. Default lexical search returns `results: []`, `abstained: null`, `unmatched_terms: []`. With `threshold: 0`, only the reason changes to `no_lexical_match` ([scope and abstention](../src/search/mod.rs#L290), [vocabulary check](../src/cli.rs#L981)).

**Interpret verification at two levels.** [Batch admission](../src/cite.rs#L184) checks every citation against the endpoint's active generation before reading files. One old citation (`generation_unavailable`) or a citation that is not an exact member (`invalid_citation`) refuses the whole batch: even a current citation submitted alongside it gets no verdict. After a generation change, read the relevant passage again and use its new citation within the client's existing budget; never repair a citation by editing its fields.

On success, match each submitted citation to its exact returned record. `valid` means the bytes matched at the cited offset; `moved` means they matched uniquely elsewhere in the file. Keep the original citation and report the relocation. `stale` and `missing` leave current support unresolved. A [bounded verify response](../src/cli.rs#L790) can omit trailing records and set `truncated: true`. Any citation without a returned verdict remains unresolved; retry within budget or leave it out of the answer.

### Test The Complete Evidence Path

Start with the existing checks for [Stage 0](ADR_ONTODOC_AGENTIC_RETRIEVAL.md#stages). The table identifies assertions in source, not new test runs.

| Contract | Existing checks |
| --- | --- |
| Empty results, vocabulary, scope and optional cutoff | [Threshold and no-threshold cases](../src/search/mod.rs#L692), [scope filtering](../src/search/mod.rs#L808), [scope-independent vocabulary](../src/cli.rs#L2100) |
| Cited search, source changes and relocation | [MCP search and stale citation](../tests/mcp.rs#L269), [CLI moved span](../tests/cli.rs#L170) |
| Withheld text, truncated read and omitted neighbours | [Citation-only hit and truncated read](../tests/mcp.rs#L92), [related omissions on both transports](../tests/http.rs#L283) |
| Neighbour discovery, batch refusal and recovery | [Cited neighbours and uncited mentions](../tests/mcp.rs#L333), [mixed batch rejected before file reads](../src/cite.rs#L428), [missing file and generation recovery](../tests/mcp.rs#L373) |

The first candidate for a separately scoped regression is the “Plant” example above. Its observable assertions are specific: the child sentence appears in the L1 text, is absent from the ranked chunk's read, and appears in the child's read; the two citations differ and both verify as `valid` against unchanged files. This tests the distinction a client needs without pretending to test its judgment or the quality of an answer.

### Keep Mutable Accounting State Outside OntoDoc

The following ideas remain outside this service:

- personal or company memory keyed by user and subject;
- fact TTLs or domain-specific staleness policies;
- conflict resolution for mutable facts;
- accounting catalogs and compliance rules;
- persistent conversation history or generated answers;
- SQLite or another writable state store beneath a corpus.

Keep private company facts in the consuming application's protected store. It may consult OntoDoc for shared statutes or procedural guidance. The [service ADR](ADR_ONTODOC_SERVICE.md#folder-scoped-http-mcp-architecture-accepted-not-implemented) gives every authenticated service user equal read access to all exposed corpora. Ingress supplies TLS and authentication; neither a folder endpoint nor a search scope provides tenant isolation.

### Defer New Server Diagnostics

The accountant project's section-known and conflict states suggest possible future diagnostics, but OntoDoc's current signals do not distinguish every case. For example, an agent cannot currently learn from `search` whether an unmatched concept exists under another heading, or whether two documents state incompatible procedures without reading both.

The [evidence and diagnostics ADR](ADR_ONTODOC_EVIDENCE_DIAGNOSTICS.md) proposes richer provenance. A change to the wire contract requires a service-ADR amendment. Each server call stays within its endpoint: no cross-corpus search, ranking, verification or fallback. An authorized client may compare passages retrieved separately and must verify each citation at its originating endpoint.

## Contract And Implementation Boundary

The existing tool path is `src/mcp.rs::OntoDocServer` → `src/cli.rs::App` → the search, assembly, citation and store owners. This proposal needs no change to those owners, the storage schema, ranking defaults or the five read-only tools. Model calls, embeddings and outbound network requests stay outside the retrieval path.

Any follow-up test requires its own approved task with a named write set, an uncovered assertion and a focused validation command.

## Consequences

The proposed direction gives agents a clearer way to distinguish missing evidence from missing documents, stale bytes from incorrect facts, and citation validity from answer support. It reuses capabilities OntoDoc already exposes.

Clients bear the cost of an additional read when a preview points outside its cited chunk. They own query formulation, source comparison, answer synthesis and prompt-injection defenses. When their call or byte budget runs out, they may have to report a claim as unresolved.

The accepted service contract, storage schema, retrieval defaults, task order and evaluation custody remain unchanged.

## Acceptance Prerequisites

The proposed decision is limited to Stage 0 client guidance. Acceptance would neither schedule the candidate regression nor settle model-driven query reformulation. The latter remains an open decision in the [agentic retrieval ADR](ADR_ONTODOC_AGENTIC_RETRIEVAL.md).

Before making any retrieval or answer-quality claim, register a fresh workload and follow the service ADR's split, review, freezing, power, statistical and custody requirements. The consumed held-out set cannot be reused.
