# Measured benchmark results

The December 15 Windows campaign ran on an Intel Core i5-13420H with 12 logical CPUs and 16.8 GB RAM, Windows build 26300, Rust 1.100.1, Node 22.17.0 and the TypeScript SDK 2.4.0. The release binary included the serde_json patch and used WAL FULL. Node returned no usable filesystem type identifier on this host. The temporary working directory was on the local Windows volume. This run used 40 timed direct and mediated operations per round after five warmups.

| Workload | Round 1 median / p95, ms | Round 2 median / p95, ms |
| --- | ---: | ---: |
| Direct create-new write | 6.66 / 10.11 | 4.25 / 6.76 |
| Mediated create-new write | 22.29 / 28.44 | 20.05 / 23.99 |
| Added median latency | 15.63 | 15.80 |
| Denied request | 6.88 / 10.64 | 6.26 / 7.02 |
| Denser contract mediated write | 21.34 / 25.64 | 22.32 / 27.92 |
| Verify 174 receipts with checkpoint | 81.20 / 85.08 | 74.93 / 81.57 |
| Baseline replay of 77 evaluations | 91.73 / 105.04 | 110.48 / 131.21 |
| Sequential comparison of 77 evaluations | 97.41 / 124.97 | 120.52 / 135.08 |
| Bounded search and CLI output | 31.58 / 48.29 | 30.28 / 57.82 |
| Session API | 5.97 / 9.07 | 5.14 / 12.11 |
| Receipt list API | 6.70 / 12.20 | 5.50 / 13.66 |
| Initial SSE snapshot on reconnect | 5.58 / 13.26 | 5.80 / 9.55 |

Direct sequential throughput was 145 and 231 operations per second across rounds. Mediated throughput was 42 and 49. Anchored verification processed roughly 2,153 and 2,399 receipts per second including process launch. Baseline replay processed roughly 816 and 684 recorded evaluations per second. Denial left the upstream count unchanged. Signed analysis also left the counters unchanged. The approval-specific CLI review took 53 and 56 ms, with exact resubmission taking 21 and 22 ms. Human review time was outside the measurement.

| Allow-rule count | Median policy, Âµs | Median signed authorization, ms | Median signed intent, ms | Median signed outcome, ms |
| --- | ---: | ---: | ---: | ---: |
| 1 | 0.08 | 4.26 | 3.98 | 4.08 |
| 64 | 0.40 | 4.27 | 3.79 | 3.81 |
| 256 | 0.71 | 4.34 | 3.86 | 3.83 |

Each transaction stage includes signing and a durable commit. The measurements establish combined cost and do not separately measure an unsigned persistence path. The direct path varied markedly between rounds. These are local observations on small synthetic workloads. Raw Windows reports are retained in `target/m6/performance-2026-12-15.json` and `target/m6/stages-2026-12-15.json`. The earlier 12-sample smoke report remains unchanged. [Reproduction and definitions](methodology.md)

## Candidate dependency rerun

The optimized Serde 1.0.230 rerun measured direct medians of **6.12 and 6.19 ms** and mediated medians of **26.32 and 26.15 ms**. Added latency was **20.20 and 19.97 ms**. Direct p95 was 9.01 and 10.95 ms. Mediated p95 was 42.22 and 39.97 ms. The corresponding mediated throughput was 36 and 34 operations per second. Denial medians were 7.28 and 7.64 ms with zero added upstream effects. The four contention responses completed in 3.12 and 2.65 ms. The controlled timeout case produced one invocation and an unknown outcome. Its original measurement included cleanup and took 1.23 and 1.20 seconds. The runner now captures response time before shutdown.

Anchored verification of 174 receipts had medians of 75.75 and 83.87 ms. Baseline replay of 77 decisions had medians of 100.55 and 100.14 ms. Counterfactual replay had medians of 112.95 and 93.60 ms. The depth-two counterexample had medians of 32.02 and 21.82 ms including process launch. Session API medians were 6.25 ms in both rounds. Receipt list medians were 7.04 and 7.55 ms. SSE initial snapshot medians were 5.81 and 9.54 ms.

The 1, 64 and 256 allow-rule groups measured per-evaluation medians of 0.155, 0.731 and 1.022 Âµs. Median signed authorization commits were 5.11, 5.17 and 4.92 ms. Intent commits were 4.43, 4.44 and 4.26 ms. Outcome commits were 4.42, 4.58 and 4.41 ms. Local test and compilation activity overlapped portions of the wider campaign. The performance figures are descriptive and cannot attribute differences solely to dependency changes.

[Raw candidate benchmark](data/windows-performance.json) Â· [Raw transaction benchmark](data/windows-stages.json)

## M7 workflow measurements on Windows

Optimized binary built from `1a7f8b0e20d035918f3ac2e26811bb9ed18ea466`. The later implementation fix changed TypeScript link rendering only. The Rust source and lockfile remained identical. Each cell reports median and nearest-rank p95 in milliseconds. Each path and round used five warmups and 24 samples per category.

| Operation | Standalone R1 | Workflow R1 | Standalone R2 | Workflow R2 |
| --- | ---: | ---: | ---: | ---: |
| Signed MCP success | 20.60 / 27.14 | 23.14 / 29.23 | 22.74 / 26.17 | 22.48 / 24.45 |
| Cross-tool clearance denial | 8.14 / 10.35 | 7.50 / 9.01 | 6.82 / 9.12 | 7.66 / 9.38 |
| Signed pause/resume pair | â€” | 106.60 / 138.79 | â€” | 96.71 / 113.89 |
| Anchored offline verification | 69.04 / 75.70 | 110.76 / 138.06 | 91.26 / 103.93 | 83.91 / 92.97 |
| Baseline workflow or standalone replay | 84.25 / 91.63 | 144.02 / 167.33 | 115.20 / 153.88 | 98.65 / 121.92 |

Signed MCP calls include IPC, schema validation, reservation, attempt, outcome and SQLite WAL FULL evidence commits. The control pair includes two authenticated CLI invocations. Offline rows include CLI process startup and differ in signed input length because workflow runs include lifecycle records. The paired rounds show host noise and do not isolate a fixed per-operation overhead. [Raw samples and environment](data/windows-workflow.json) Â· [Methodology](methodology.md)

## M8 managed configuration on Windows

The extracted optimized archive at `2b9ee338e41d2407b3e531d9d6ab0002c8b04c45` supplied the executable for two balanced rounds using the same three configured fixture processes. Each metric has 24 measured samples after four warm-ups. Values below are median / p95 in milliseconds.

| Workload | Workflow round 1 | Managed round 1 | Managed round 2 | Workflow round 2 |
| --- | ---: | ---: | ---: | ---: |
| Signed governed dispatch | 21.69 / 25.49 | 19.68 / 23.10 | 19.69 / 22.21 | 23.18 / 45.55 |
| Server lookup | â€” | 34.65 / 55.43 | 20.26 / 47.32 | â€” |
| Policy lookup | â€” | 36.32 / 48.23 | 21.34 / 45.41 | â€” |
| Strict policy compilation | â€” | 26.88 / 41.85 | 14.95 / 38.09 | â€” |
| Snapshot compatibility preview | â€” | 40.36 / 55.47 | 23.65 / 80.75 | â€” |
| Activation with signed record and durable commit | â€” | 44.93 / 65.76 | 26.91 / 45.63 | â€” |
| Anchored evidence verification | 55.48 / 66.09 | 70.43 / 99.45 | 19.94 / 22.59 | 35.63 / 105.26 |
| Baseline replay | 72.22 / 94.33 | 87.04 / 94.47 | 21.43 / 29.27 | 37.14 / 103.63 |

The timed activation includes CLI and operator transport, validation, SQLite commit and signature creation. Verifier and replay measurements read their own artifacts, and the managed bundle contains extra lifecycle records. The same host showed substantial variation across rounds. These observations characterize the tested workload. [Methodology](methodology.md) Â· [Raw final samples](data/windows-management.json)

The earlier samples represent superseded implementation sources. [First implementation samples](data/windows-management-preliminary-c26b229.json) Â· [Recovered implementation samples](data/windows-management-preliminary-24c52dd.json)

## M9 Windows multi-context authorization

The optimized Windows command used Rust 1.100.1 and Node 24.23.0.
The source was e5bcd57f47ecc2a4096a10d7467f46af550afab8. The
[raw CLI samples](ww-m9-01-windows.json) identify the binary digest, host,
two warmups and ten samples per stage. Legacy managed and multi-context
runs use the same production build, real counting writer, full SQLite
durability and signed evidence. Command times include process startup
where the harness invokes a fresh CLI. With ten samples, nearest-rank
p95 is the maximum measured result.

| Mode | Operation | Median in ms | p95 in ms |
| --- | --- | --- | --- |
| Legacy managed | MCP signed dispatch | 19.58 | 22.46 |
| Legacy managed | Gateway catalog inspection | 750.69 | 824.72 |
| Legacy managed | Anchored evidence verification | 18.36 | 32.90 |
| Legacy managed | Baseline replay | 21.03 | 41.98 |
| Multi-context | MCP signed dispatch | 20.36 | 26.76 |
| Multi-context | Scoped approval challenge | 7.55 | 12.55 |
| Multi-context | Authenticated scope-filtered lookup | 25.80 | 36.82 |
| Multi-context | Scoped approval transaction | 30.82 | 43.28 |
| Multi-context | Approved exact resubmission | 18.84 | 26.50 |
| Multi-context | Signed login revocation | 41.75 | 75.41 |
| Multi-context | Gateway catalog inspection | 1058.95 | 1311.47 |
| Multi-context | Anchored evidence verification | 28.64 | 37.16 |
| Multi-context | Baseline replay | 45.52 | 52.55 |

A separate [isolated release probe](ww-m9-01-isolated-stages.json) measured
the signed hierarchical reservation at 6.41 ms median and 8.78 ms p95
over 30 samples. That reservation includes policy evaluation, accounting,
receipt signing and SQLite commit. It ends with a recorded stop before
dispatch. Pure binding lookup and scoped permission evaluation measured
119 ns and 75 ns at the median, using 30 sampled batches of 10,000 checks
after five warmup batches. Those figures exclude SQLite and IPC.
The interpreter and declared input validation measured 98.38 ms median
and 109.45 ms p95 across twenty samples after three warmups. Its 91,011,912
interpreter bytes were checked on each iteration. Catalog timings include
child startup and MCP discovery in addition to load checks. These bounded
workloads characterize this host only.

## M10 Windows mixed-transport campaign

Five optimized, isolated evaluations passed. Every run verified 55 anchored receipts, matched ten baseline decisions, released the listener on shutdown and left the four independent counters at `[1,2,2,1]` during offline analysis. No fixture failure, extra effect or accounting mismatch was observed in this bounded campaign. There was no long-running resource-leak instrument. The raw report identifies source `55735cb18fc2a895e149660985eb85d791d96fde`, whose runtime matches the later packaging correction. [Raw mixed-transport samples](ww-m10-01-windows.json)

| Workload | Samples | Median (ms) | p95 (ms) |
| --- | ---: | ---: | ---: |
| Cold owner startup | 5 | 1085.43 | 1132.06 |
| Authenticated HTTP tool listing | 5 | 12.34 | 15.56 |
| Stdio to stdio | 5 | 22.57 | 187.80 |
| Stdio to authenticated TLS HTTP | 5 | 22.78 | 351.12 |
| HTTP to HTTP SSE | 5 | 58.10 | 210.62 |
| HTTP to stdio with a one-use grant | 5 | 25.65 | 527.69 |
| Owner restart to readiness | 5 | 839.96 | 920.23 |
| Anchored verification CLI | 5 | 29.57 | 37.87 |
| Baseline replay CLI | 5 | 34.72 | 43.48 |

At five samples, each reported p95 is the longest observation. These tail timings include local scheduling and concurrent engineering test activity. They characterize this workload and provide no estimate of public-network latency.

The matched stdio benchmark on the optimized M10 executable measured 20.52/25.66 ms median/p95 for legacy managed signed dispatch and 23.07/28.79 ms for scoped signed dispatch. The isolated WAL FULL benchmark recorded 100 samples per rule count. For the smallest policy, signed authorization commit was 3.74/4.61 ms, dispatch intent 3.51/4.64 ms and outcome 3.52/4.12 ms. No transport runs in the isolated storage measurement. [Raw stdio comparison](ww-m10-01-stdio.json) · [Raw signed transaction stages](ww-m10-01-isolated-stages.json)

## M11 Windows operational measurements

Measured optimized runtime source `32d73b93db1b506ad18c1d4499363f339cb05d50` and executable SHA-256 `bb8431a29cacc8399b84594b20aa28f65e84b631eff8c89375ecf5f079427774`. Later acceptance commits add tests and the packaged guide. The final runtime correction gives evidence write errors a specific category while retaining the successful authorization, durability and transport paths measured here. The recorded timings describe the named executable. Windows x86-64 build 26300, Intel Core i5-13420H with 12 logical processors, Node 24.23.0 and the locked Cargo release profile. SQLite WAL FULL, scoped authorization and signed receipts remained enabled.

| Pairing | Timed calls | Median (ms) | p95 (ms) | Maximum (ms) | Round medians (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stdio to stdio | 108 | 21.40 | 31.08 | 127.96 | 19.25–25.97 |
| Stdio to HTTPS JSON | 108 | 29.91 | 49.41 | 159.99 | 18.98–35.97 |
| HTTP to stdio | 108 | 25.13 | 37.79 | 42.50 | 18.56–37.71 |
| HTTP to HTTPS JSON | 108 | 31.29 | 53.83 | 129.50 | 27.99–35.70 |
| Stdio to HTTP SSE | 108 | 27.50 | 44.10 | 47.79 | 19.57–32.53 |
| HTTP to HTTP SSE | 108 | 28.70 | 48.06 | 157.03 | 20.61–30.97 |

Nine fresh rounds discarded two initial calls per pairing and kept 12 timed calls per pairing. The nine successful rounds each witnessed 84 fixture effects, 275 signed receipts and a successful baseline replay. Listener release and unchanged offline witnesses passed in every round. The first exploratory round reused an output path held under exclusive creation by the stdio fixture. The harness was corrected to use distinct admitted paths and the failed round was excluded. All 648 timed calls in the final campaign succeeded. The largest outliers occurred on both stdio and HTTP. The measurements do not attribute individual outliers to connection setup, scheduling or storage.

Windows working set before the workload was 16.1 MB and after it ranged from 17.6 to 18.0 MB. The median gateway CPU delta was 1000 ms across 84 serial calls. Those are two process snapshots per round. Median live database plus WAL size grew from 493,736 to 4,886,560 bytes before shutdown. The exported JSON bundle was about 327.5 kB. The dataset includes one stdio writer, a separate stdio vault, one HTTPS JSON peer and one cleartext loopback SSE peer, with sequential requests. It does not measure peak memory, durable database size after compaction or production capacity.

Median time from gateway spawn to listener announcement was 820.41 ms. Checkpoint-anchored verification and baseline replay of 275 receipts took 58.02 and 92.26 ms median. In the separate 10-run lifecycle campaign, the median authenticated list was 10.19 ms, and the one-use grant dispatch through HTTP ingress to stdio was 19.40 ms. Approval issuance itself was outside that timed dispatch. The HTTP egress policy creates fresh connections. TLS setup is included in HTTPS dispatch and was not timed separately.

The 227.31-second repeated lifecycle campaign completed ten isolated mixed-transport and credential/CA maintenance scenarios. Each iteration witnessed six effects in the mixed-transport scenario and two in maintenance, including one effect whose response was lost. It exercised 40 gateway restarts across the two scenarios, ten signed activations, ten signed rollbacks, and rejection of obsolete trust and credentials. The scripted rejection controls assert eleven no-effect mixed-transport responses and two no-effect revoked-context responses per round. A separate pending approval also has no effect before exact resubmission. Offline checks added no effects. The ten rounds had no fixture timeout, unexpected duplicate effect, accounting mismatch or evidence verification failure. The campaign complements the 756 witnessed effects in the separate performance run. It provides bounded repeated scenario coverage with process and listener checks. It does not measure uninterrupted soak behavior.

[Raw warm dispatch and resource samples](ww-m11-01-windows-optimized.json) · [Raw lifecycle rounds](ww-m11-01-windows-reliability.json) · [Methodology](methodology.md#m11-operational-campaigns)

### Isolated M11 signed SQLite stages

On the same Windows host, the optimized storage example from `d615aed273a78917281b752a5118bfc12fb15a5e` measured 100 samples per stage after five warmups for each of three policy sizes. For the one-rule workload, signed reservation was 4.20/5.35 ms median/p95, signed attempt was 3.74/4.34 ms and signed outcome was 3.79/4.59 ms. The attempt stage had one 79.69 ms maximum without any MCP exchange. This demonstrates that runtime-visible spikes can originate in local work. The measurement does not attribute the individual end-to-end outliers. SQLite was 3.54.1 with WAL FULL. [Raw stage samples](ww-m11-01-windows-stages.json)
