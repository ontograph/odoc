# G10 — synthetic capacity record, 2026-12-19

Status: **acceptance failed**. The independent three-repeat run completed; B16 refused modified-span verification on every repeat. [Schedule and thresholds](../docs/CAPACITY.md) SHA-256 `c69b0d585f23ae35638762fb778334c253bb3f2bd30156b1af9b57e6b5a7c5e1`. Original [driver and generator](../scripts/capacity.py) `aece479c8c1fedb20784b3098758f4898a571745b5d0bce37577ff64385ac90e`. The proposed 61,200 warm offers and local-only objectives were accepted with the follow-up order. No real documents or evaluation data. Do not infer retrieval quality, remote readiness or a general size limit.

## Before timing

Dirty `042ed7561afdc347ada0219ae0d3f38d8ac91a48`, Python 3.12.3, Rust 1.95.0 x86_64-unknown-linux-gnu, Linux 6.11.0-29-generic, Ryzen 9 9950X, affinity CPUs 0–7, 112236 MiB reported memory, shared host, scratch on `/dev/nvme1n1p1` (statfs ext2/ext3 family), no cache drops. SHA-256 lockfile `9d375a77723c712c0c02e5b419de80b6cea585a187bff19810cafff0d3a57900`, release executable `8bb43f471398444fc5786cb3642d719e35b59d949ab112083575813ca85bb388`. `pins.json` records per-file source hashes, generated sorted inventory digest, artifact hashes and complete case digests before cold calls. Disposable preflight roots 48 bytes; measured roots must be reported separately.

| Profile | Generation | Five-digit-ID JSON body bytes (search/read/verify/related/status) |
|---|---|---|
| B16 | a17f39e94ab0b218c5788df68ce5cc8187ace87e99e5ba9dc6915705d2a9a72f | 116/118/374/127/92 |
| E50 | b08023bfc197fa083330f736c0f590ffbe974168ce5677f0aaacdcbf183ed8fd | 116/123/379/132/92 |

- `CARGO_BUILD_JOBS=4 cargo build --release --locked --offline` exit 0. `python3 -B -m unittest discover -s tests -p test_capacity.py` exit 1 during test-first development, then 0 (4). `python3 -B scripts/capacity.py --smoke` exit 0, 20/20 tiny warm offers, both changed spans, reload, reacquired checks and restoration correct. The initial smoke summary used the full schedule as denominator; corrected and retested before timing. `git diff --check` exit 0.
- `CARGO_BUILD_JOBS=4 cargo test --offline --locked --lib -- mcp::tests::all_handlers_refuse_busy mcp::tests::cancelled_ mcp::tests::runtime_shutdown_keeps_admission mcp::tests::shared_global_permits mcp::tests::admitted_calls_overlap mcp::tests::auto_index_ mcp::tests::cache_reuses_shared_index http::tests::in_flight_cap_refuses_without_queueing http::tests::dropped_request_still_finishes_and_releases_its_slot` exit 0 (15). `CARGO_BUILD_JOBS=4 cargo test --offline --locked --test http` exit 0 (10). These debug checks cover cancellation, held permits, failure, cooldown and recovery semantics, not release timings or proof of simultaneous saturation in production.
- OntoIndex stale/degraded: untracked harness absent from committed graph; source inspection is authority. Scoped analysis only saw two tracked plan sections. No service code or permit changes for G10.

## Interrupted first attempt and diagnostic controls

`python3 -B scripts/capacity.py --run` exit 1 during first B16 recovery: `verify` exited 1, the driver assumed a successful CLI response and never wrote its cumulative report. Both repeat-zero JSONL files contain 1,020 ordered complete cycles. SHA-256 B16 `14850726f8a602779f4aca78b46df38c4c46dd06ef78b2be001ff4ab6fc5175d`, E50 `6d04a156176b42837b59f8e90ed0e61d31e61e75da7fd9ab25572221340662cb`. Recomputed with `capacity_verdict` and `capacity_totals`: 20,400 warm successes, no warm refusals/errors, 40,800 unsent. Cold times, wall time and process RSS not recovered. Diagnostic only; never splice these rows into another run.

| Profile | search | read | verify | related | status |
|---|---:|---:|---:|---:|---:|
| B16 p95/p99 ms | 40.39/58.00 | 34.94/48.52 | 1.23/4.41 | 36.81/51.59 | 33.95/54.05 |
| E50 p95/p99 ms | 335.53/507.22 | 295.47/488.57 | 0.67/4.10 | 303.65/500.78 | 287.06/481.83 |

The original traceback did not show stderr. On the exact B16 generation, unchanged bytes verified `valid`; the same-length edit produced CLI `cap_exceeded` and shortening the file to 1,024 bytes gave `stale`. The original 1,163-byte span no longer occurs. Checking all 2,094,966 candidate windows plus the initial offset would charge 2,436,446,621 SHA input bytes. `src/cite.rs:149-170,237-265` stops at the ADR's 128 MiB budget (115,406 whole hashes here), before a complete negative verdict. This is a safe refusal, not `stale`. No change to the cap, data, span, admission or acceptance rule.

Revised driver SHA-256 `69694fedf1f995f354beae75c0c92e612bcf82c06e6054fa72f6dfcdc1ffec06` records the CLI and HTTP refusal separately, fails that objective, continues independent publication/reload checks and preserves reports on recovery exceptions. `python3 -B -m unittest discover -s tests -p test_capacity.py` exit 1 (original exception and lost report), then 0 (6 passed, no skips). Release build, smoke and whitespace commands above exited 0. A separate full-size recovery-only probe compared both regenerated manifests to the first pins, then ran `capacity_recovery` on each and checked the original status after restoration. Exit 0: B16 failed with `cap_exceeded` on both transports, E50 returned `stale` as required. Reload, new citation and restoration succeeded on both. These diagnostic observations do not replace the missing first-attempt timings.

## Independent repeat series

`python3 -B scripts/capacity.py --run` exit 1 (failed objective, not a crash). Revised driver, unchanged release executable, protocol and fixture manifests. Output `$TMPDIR/odoc-capacity-egd3mq2j`; SHA-256 `pins.json` `c88188eb8b459e0f49cb2290e8f3a9d6cb42f3e010c86b28db0ee0c7e77b39d0`, `report-2.json` `685a1b29ee1a8bf0a9a27d543b46716240aae230634f5b95683821e024f8d6c6`. Standalone Python reconciliation exited 0: matched current build manifest, original fixture pins, all cumulative reports, ordered cycles and reconstructed `capacity_verdict` rows for all six logs. No first-attempt samples included.

61,200 planned, 61,200 offered, 61,200 correct warm replies, zero unsent, errors, busy or retries. All 30 warm cells met targets. Each row has 4,080/2,040/2,040/1,020/1,020 successful requests in column order. Nearest-rank p95/p99 in milliseconds, not pooled:

| Repeat/profile | search | read | verify | related | status |
|---|---:|---:|---:|---:|---:|
| 0 B16 | 19.24/20.41 | 16.43/17.45 | 0.63/0.84 | 17.48/19.37 | 16.39/16.85 |
| 0 E50 | 216.31/226.87 | 213.69/222.48 | 0.38/0.45 | 215.66/224.25 | 213.30/223.88 |
| 1 B16 | 34.63/49.62 | 30.83/41.21 | 1.09/4.35 | 33.88/51.00 | 29.27/39.22 |
| 1 E50 | 277.06/479.14 | 267.22/470.76 | 0.51/3.49 | 267.67/422.13 | 259.50/470.80 |
| 2 B16 | 24.70/46.75 | 20.10/41.20 | 1.10/3.52 | 22.38/43.90 | 19.26/37.43 |
| 2 E50 | 252.41/414.17 | 244.20/379.21 | 0.58/3.07 | 246.28/359.90 | 249.64/339.43 |

Separate controls in seconds. Changed is HTTP verification before publication: B16 returned `cap_exceeded` instead of `stale` on **both** CLI and HTTP each time; E50 returned `stale` on both. All cold probes, reloads, reacquired citations and restorations succeeded. The refusal is not equivalent to a negative verdict. No verification limit was raised.

| Repeat/profile | Cold | Changed | Publish | Reload | Reacquired | Publish original | Restore |
|---|---:|---:|---:|---:|---:|---:|---:|
| 0 B16 | 0.5344 | 0.0854 | 0.3898 | 0.5295 | 0.0007 | 0.3914 | 0.5276 |
| 0 E50 | 1.1959 | 0.0006 | 1.0222 | 1.2537 | 0.0004 | 1.0433 | 1.1876 |
| 1 B16 | 0.5393 | 0.0970 | 0.4563 | 0.5590 | 0.0007 | 0.4064 | 0.5492 |
| 1 E50 | 1.1819 | 0.0029 | 1.1391 | 1.3675 | 0.0006 | 1.2706 | 1.3785 |
| 2 B16 | 0.6099 | 0.0860 | 0.4006 | 0.5331 | 0.0007 | 0.4787 | 0.5660 |
| 2 E50 | 1.3629 | 0.0006 | 1.1885 | 1.3080 | 0.0005 | 1.0718 | 1.2776 |

Warm elapsed seconds (slower client): 1700.616, 1813.585, 1826.373. Server peak RSS KiB: 612600, 626592, 628280. All three listeners exited 0. Keep G10 open: a recovery-policy decision or a separately approved implementation is required; the stronger concurrency controls below also remain unverified.

## 2026-12-20 — verification boundary follow-up

G10 remains open. The [release-binary regression](../tests/test_capacity.py) uses one disposable B16-sized file and keeps its indexed 1,163-byte citation unchanged. For a current file of length N, checking the original position and all candidate windows costs `(N - 1163 + 2) × 1163` input bytes when no second match stops the search. At 116,567 bytes the CLI and HTTP returned `stale` for absent text and `moved` for a unique match at byte 1. At 116,568 bytes both cases returned `cap_exceeded` on both interfaces. Restoring the original bytes returned `valid`. A refusal therefore cannot stand in for `stale`, even when the changed file contains a match. This checks the byte budget, not the independent call limit.

- `CARGO_BUILD_JOBS=4 cargo build --release --locked --offline` exit 0; executable digest unchanged. `python3 -B -m unittest discover -s tests -p test_capacity.py -v` exit 0, seven passed without skips. `python3 -B scripts/capacity.py --smoke` exit 0, 20/20 tiny warm offers; not a capacity verdict.
- `CARGO_BUILD_JOBS=4 cargo test --offline --locked --lib -- mcp::tests::all_handlers_refuse_busy mcp::tests::cancelled_ mcp::tests::runtime_shutdown_keeps_admission mcp::tests::shared_global_permits mcp::tests::admitted_calls_overlap cite::tests::` exit 0, 20 passed. These do not hold four actual admitted operations across two corpora while probing an indexed third, or demonstrate sibling success during local refusal. A deterministic test inside `src/mcp.rs` needs separate write approval.
- Rechecked the independent series above: pins and final report hashes match, `capacity_manifest()` matched, and reconstructing all 30 warm cells from six ordered cycle logs reproduced the reported verdicts and totals. No new `--run`: the driver, executable and protocol are unchanged and the failed recovery criterion still applies. No change to acceptance, service or task order.

## 2026-12-20 — admission control and disposition

The owner authorized only a test addition to `src/mcp.rs` and accepted closing the measurement as **failed** so that local G15 and G09 can proceed. This supersedes the open status above. No size, capacity or deployment claim. B16 still fails the original objective; `cap_exceeded` remains a refusal.

`CARGO_BUILD_JOBS=4 cargo test --locked --offline --lib shared_global_and_per_corpus_permits_refuse_then_restore` exited 0. Four actual blocking closures signalled after snapshot acquisition. With A full, A refused without extra work while indexed B completed. With A and B full, indexed C refused without work, then succeeded after one release. All jobs finished and permits returned. This debug control tests the registry and handlers, not release throughput or network timing. Removing only the new test in memory reproduced the prior `src/mcp.rs` SHA-256 `0dcdd6bf578a5c3040b561e27d2ffb4878d8528a1cd6a6d240051cf548c8b6c7`.

`cargo fmt --check` exited 1 then 0 after assertion wrapping. `CARGO_BUILD_JOBS=4 cargo clippy --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=4 cargo build --release --locked --offline`, `python3 -B -m unittest discover -s tests -p test_capacity.py` (7 passed) and `git diff --check` exited 0. The rebuilt 0.1.2 executable (`1ab6140143055772ab00e309f41e763101d8fa22743ac80acfeafbd966f0e10d`) differs from the timed binary. No rerun or transfer of the earlier `--run` result to this build. The recorded exit 1 stands.

## Separate controls and first run identity

- Before the full run, a disposable Python invocation of `scripts.capacity` prepared both full profiles, started a separate release listener and issued the same search from four persistent connections (two per corpus), synchronizing before each of 20 rounds. Exit 0: 40/40 correct per corpus, no refusals; process peak 327804 KiB. This is contention, not proof of permit saturation.
- `target/debug/deps/ontodoc-8f0c133acd65a975 --test-threads=1 mcp::tests::shared_global_permits mcp::tests::admitted_calls_overlap mcp::tests::cancelled_cold_reload mcp::tests::cancelled_waiter` repeated 20 times, all exit 0 with four passes each. Separate global and local permit controls use held test permits; they do not prove four simultaneously blocked real operations with an indexed third corpus or simultaneous sibling progress during local refusal. Those stronger observations remain unverified.
- `python3 -B scripts/capacity.py --run` started, output `$TMPDIR/odoc-capacity-naq0yea1`, `pins.json` SHA-256 `2d3e29ec235fd40bb11650c6676a93acb6a87fa0969bfb2b30a8bed404ba2c22`. Both roots 48 bytes, both expected generations, CLI case hashes and build manifest confirmed. No verdict from partial logs.
- During the first repeat, separate tiny release controls ran on the same host, not on the measured listener: `PYTHONPATH="$PWD" python3 -B "$TMPDIR/odoc-controls.nInau4ED/control.py"` exit 0, transient script SHA-256 `ee52748ea183870a40b5cfb16505ff97a433561ac596008b65f0ede4ccf6b4e0`. Two 1024-byte synthetic files initially. Stdio auto-index after edit 0.028087 s; failed refresh under held index lock 0.003549 s; immediate unlocked cooldown probe 0.000103 s, both stale on the same generation. Fresh after 31 s wait, call 0.054471 s. Offline disposable active artifact fault, HTTP `corrupt` without result in 0.001114 s. From refusal through shutdown, exact byte restoration, CLI validation, restart and correct reply 0.022656 s; restart to listener announcement 0.001073 s, restored status 0.000513 s. Descriptive only, not a downtime guarantee.
