# Local capacity acceptance protocol (G10)

These are targets, not a size recommendation or a remote deployment claim. Use native Linux, Python 3.11+ and the project Rust toolchain. Do not change the service, permits, caching, freshness or fixtures during the run. Only use the temporary synthetic roots created by the [driver](../scripts/capacity.py). Allow hours, at least 1 GiB of scratch space and 51,000 free inodes. No corpus path is accepted.

1. `CARGO_BUILD_JOBS=4 cargo build --release --locked --offline`
2. `python3 -B -m unittest discover -s tests -p test_capacity.py`
3. `python3 -B scripts/capacity.py --smoke` checks the driver with tiny disposable fixtures; no percentile verdict.
4. `python3 -B scripts/capacity.py --run` prints the results directory. Preserve pins.json, cycle logs and the last cumulative report. Require a zero exit, all three complete repeats and the separate controls before claiming support. An interruption, absent record or unverified control cannot pass.

## Fixed schedule

Two independent stores on one HTTP listener at 127.0.0.1, four global work permits and two per corpus. No proxy or TLS. No OS cache flush. Each of three fresh server processes starts with concurrent cold status probes. Then one closed-loop client per corpus uses a persistent HTTP connection, one request outstanding, no retries or think time. Synchronize before each of 1,020 cycles. Include waiting in warm wall time (longer client elapsed); exclude it from per-request latency. This is not a fixed arrival rate.

B16 has 16 × 2,096,128 bytes, E50 has 50,000 × 1,024 bytes under 50 directories. Both contain a repeated short paragraph. Read and relate the first chunk of the first file; verify that unchanged citation. Search for the fixed shared term with lexical defaults. Compare full decoded responses against preflight CLI outputs, including freshness, generation and any structured copy. The driver pins the case hashes and records inventory, build, artifact and request identities before cold probes. These fixtures match size profiles, not prior benchmark content.

Cycle: search, read, verify, search, related, search, read, verify, search, status. Per profile per repeat: 4,080 searches, 2,040 reads, 2,040 verifications, 1,020 related and 1,020 status requests. Total 61,200 warm offers. JSONL rows contain zero-based cycle and ordered outcome/seconds pairs, not bodies. Report each profile × tool × repeat separately. Include typed busy, HTTP refusals, malformed or wrong replies, transport errors and timeouts. Stop new work on unexpected failure, drain the peer and account for unsent requests, including later repeats. The socket timeout is 10 seconds; a complete response arriving after 10 seconds is also a timeout, not proof the server stopped work.

## Decisions fixed before measurement

- Per cell: at least 1,000 successful samples; nearest-rank successful p95 ≤ 1 s and p99 ≤ 2 s from monotonic request start to complete response. Typed MCP busy ≤ 1% of offers. No unexpected errors, missing work or pooling across cells.
- Per process and corpus: cold status, first correct status after changed publication and after restoration each ≤ 5 s. A modified span must be stale before reindexing and a reacquired citation valid afterward. Measure trusted CLI publication separately; the target excludes operator time. Peak server RSS from Linux wait4 through exit ≤ 2,097,152 KiB, excluding driver and CLI. No subtraction of high-water marks.
- Separate controls: repeated contention with two clients per corpus, local versus global refusal, cancellation during reload and admitted work, corruption/restart and opt-in stdio stale refresh. Keep refusal and stress observations separate from warm objectives. Check actual permit ownership with test barriers, not just concurrent send times. No readiness claim if isolation or recovery is unverified. See the [run record](../.memory-bank/audit_session-2026-12-19-capacity.md).
