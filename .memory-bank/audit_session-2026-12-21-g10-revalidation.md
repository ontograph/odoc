# G10 — post-fix synthetic capacity, 2026-12-21

**Passed on this pinned local build and workload.** The owner selected the local G10 rerun after the B16 fix. The [December 19 run](audit_session-2026-12-19-capacity.md) still failed; this is a separate measurement using the same [protocol and thresholds](../docs/CAPACITY.md). No production source, schema, workload or threshold changed during the rerun.

## Run identity

- 00:04:07–01:35:27 MSK; Linux 6.11.0-29-generic x86_64, glibc 2.39, Rust 1.95.0, Python 3.12.3, affinity CPUs 0–7. Shared host, no cache drop, loopback only.
- Dirty base `042ed7561afdc347ada0219ae0d3f38d8ac91a48`; exact source hashes in the pins. Executable SHA-256 `93dc402f2afbd2ec2ba5a3deb6c3a942d14328254657bba708a161453542e65c`; driver SHA-256 `cb92e69bffd21c3a6ca4136b7ae2c983cc810179c91628293b80bd8604450afe`. The corrected driver applies typed JSON checks; fixture, case, generation and artifact pins matched the separate preflight and the historical generation/case identities.
- SHA-256: `pins.json` `5a5286429a717c9a7e5dd45d44b28ad62ab7f910e3ddfc31d402463fec3d3216`; `report-2.json` `5afad4ab229fff8ebc3d4f27eeff4037a2f7c99dac3ca329be781861693f1f58`; independent reconciliation `be051da300005885bb693da3cae13e676607d283a806eb8b4efb5ed3234bada0`. The timed JSONL and reports are local synthetic artifacts, not installation assets.

## Results

| Check | Observation | Target |
| --- | --- | --- |
| Warm requests, B16 and E50, three repeats | 61,200 planned/offered/succeeded; zero busy, errors or unsent | Complete accounting; at least 1,000 successes and at most 1% busy per cell |
| Warm latency, worst per-cell nearest ranks | p95 0.273 s; p99 0.374 s; all 30 cells passed | p95 ≤ 1 s; p99 ≤ 2 s |
| Cold status | Worst 1.537 s | ≤ 5 s |
| Peak server RSS | 646,948 KiB | ≤ 2,097,152 KiB |
| Edit, reload, reacquisition and restoration | Both corpora passed in all three repeats; B16 returned `stale` before reindexing | All three processes exit cleanly; correct status after reload and restoration ≤ 5 s |

## Controls and verification

- `CARGO_BUILD_JOBS=4 cargo build --release --locked --offline`, `python3 -B -m unittest discover -v -s tests -p test_capacity.py` (9 passed), `python3 -B scripts/capacity.py --smoke`, `python3 -B scripts/capacity.py --run`, independent raw-log reconciliation and `git diff --check`: exit 0. Worktree inventory matched before and after the timed series. Two independent reconciliation tests passed.
- `CARGO_BUILD_JOBS=4 cargo test --locked --offline --lib` with focused admission, cancellation, auto-index and corruption selectors (15 passed) and `CARGO_BUILD_JOBS=4 cargo test --locked --offline --test http --test mcp -- --test-threads=1` (29 passed): exit 0. Barrier tests check permit ownership after cancellation or refusal.
- Separate release-binary controls passed: two persistent clients per corpus, 20 synchronized rounds (40/40 `ok` for each corpus) and status afterward; corrupt generation refused without mutation and loaded after exact restoration and restart; persistent stdio served stale during a publisher lock and at sampled points up to 28 s into cooldown, then served the new generation after 31 s. Not included in warm latency.
- Two read-only DeepSeek Flash preflight reviews completed. No deployment, integration with an ingress, external client load, corpus migration, retrieval-quality experiment or held-out access took place. The timing result is not a measurement of a subsequently packaged binary.
