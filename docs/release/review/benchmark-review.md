# Benchmark assurance

The retained M6 comparison used two alternating rounds of 40 timed create-new writes per path after five excluded warmups, identical SDK and payload, and an independent effect count and content check. The test verifies response and file correctness before recording each sample. The optimized mediated path uses the real contract evaluator, signed transactions and SQLite WAL FULL. The direct path uses the same upstream fixture and a comparably checked write. Offline CLI timings include process launch and JSON decoding. No efficacy claim should extrapolate the timings to arbitrary workloads. [Methodology](../../benchmarks/methodology.md)

| Historical result | Round 1 | Round 2 |
| --- | ---: | ---: |
| Direct p50 / p95, ms | 6.12 / 9.01 | 6.19 / 10.95 |
| Mediated p50 / p95, ms | 26.32 / 42.22 | 26.15 / 39.97 |
| Added p50, ms | 20.20 | 19.97 |
| Verification of 174 receipts p50, ms | 75.75 | 83.87 |
| Baseline replay of 77 decisions p50, ms | 100.55 | 100.14 |

The JavaScript report uses the nearest-rank p50 and p95. A conventional mean of the two central observations gives p50 values of 6.151/6.189 ms direct and 26.511/26.217 ms mediated. The raw round 2 mediated p95 is 39.9747 ms, which rounds to 39.97 at two places. The historical prose used 39.98. Both calculation conventions and Rust stage results are retained in the [recalculation](benchmark-recalculation.json).

Rust reported 100 samples per stage and five warmups. Per-evaluation medians were 0.155/0.731/1.022 µs for 1/64/256 rules. Transaction medians were 4.92–5.17 ms for signed authorization, 4.26–4.44 ms for signed intent and 4.41–4.58 ms for signed outcome. These observations measure persistence and signing together. They provide no independent estimate of signing cost, and summing stage medians does not derive the integrated p50.

The mediated-to-direct p50 ratio was roughly 4.22–4.30 in the historical fixture. The extra time is most visible on small, quick, serial tool calls. A fixed additional cost of the same size would represent a smaller fraction of a longer tool call, but the existing measurements do not establish that cost for another workload or concurrent clients. The test uses one local Windows machine and a single in-flight tool call per session. The timeout and contention fixture tests observed behavior under a bounded case. The review retained the failed first concurrent reproduction, where the hanging fixture’s startup catalog missed its deadline. That attempt produced no results file and contributes no samples.
