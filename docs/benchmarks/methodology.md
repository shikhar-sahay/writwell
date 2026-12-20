# Benchmark methodology

Build the locked CLI in release mode and build the frontend. Set `WRITWELL_BINARY` to the exact optimized executable and run `node --test integration/mcp/benchmark.mjs` at the repository root. The default is two alternating rounds, five warmup writes and 40 measured writes per path per round. Set `WRITWELL_BENCH_REPORT` to a new path for each run. The report contains individual samples, environment, workload settings and commit identity.

Direct and mediated paths use the same TypeScript 2.4.0 client and upstream filesystem fixture, matching create-new operations, payloads and independent effect checks from isolated directories. Times include client round trip and harness file verification in both cases. Added median latency is mediated minus direct. Denied attempts are a separate workload with zero effects. Approval subprocess timing excludes human deliberation. A single stdio gateway allows one in-flight operation. The saturation case measures busy replies on that session and a controlled timeout. The timeout fixture uses a four-second request deadline, which also covers startup discovery. Compare timeout durations only for the same configured deadline. This scenario measures a single session with contention and does not measure parallel throughput.

Pure policy and durable SQLite stages are measured by `cargo run --locked --release -p writwell-storage --example measure_stages`. Each group has five warmups and 100 timed samples. Policy timings divide a 1,000-evaluation batch by its count. Signed authorization, dispatch intent and outcome timings include real production transactions and corresponding journal commits. The isolated stage sample has no upstream transport. SQLite remains WAL FULL in all measured durable paths.

Offline evidence, replay and bounded analysis timings include CLI process launch and result decoding. API timings include HTTP and decoding. SSE measures first committed snapshot after each reconnection. Throughput is calculated from mean elapsed time. JavaScript reports nearest-rank percentiles, including p50 (the lower central observation for an even sample count), and suppresses p99 below 100 samples. The comparison helper reports a conventional pooled median. Compare compatible JSON reports with `python scripts/compare-performance.py baseline.json candidate.json`. Shared runner timing is descriptive and never a hard performance threshold.

Results depend on the host, filesystem, runtime versions, antivirus and scheduler. Startup timing is separate from operation timing. [Observed results](results.md)

## M7 workflow comparison

Build `cargo build --locked --release -p writwell-cli`. Set `WRITWELL_BINARY` to that release executable, `WRITWELL_BENCH_COMMIT` to its source commit and `WRITWELL_BENCH_REPORT` to a new local JSON path. Run `node --test integration/mcp/workflow-benchmark.mjs`. The same two independent configured fixture processes and policy run in alternating standalone and workflow order. Every sample group discards five warmups and keeps 24 timings. Median uses the middle pair and p95 the nearest-rank method. The workflow lifecycle measurement is a pause/resume pair through the authenticated CLI. Durability and receipt signing stay enabled. The verifier and replay use an independently retained local anchor. Raw data records machine and executable identity. These measurements describe this host and fixture.

## M8 managed configuration

Use an optimized locked CLI and `node --test integration/mcp/management-benchmark.mjs` with the absolute `WRITWELL_BINARY` path, full `WRITWELL_BENCH_COMMIT` and a fresh `WRITWELL_BENCH_REPORT` path. Two balanced rounds use the same three local fixture processes and equivalent workflow requests. Each metric records 24 measured samples after four warm-ups. CLI queries, compilation, compatibility and activation include client startup and any authenticated local transport. Activation includes signature, SQLite commit and in-memory publication. Offline verification and replay include loading and parsing their artifacts. All mediated samples retain production SQLite durability and evidence. Treat the single-host measurements as workload characterizations.

## M9 context measurements

The context benchmark uses an optimized exact-source executable and the
same counting MCP writer in legacy managed and opt-in scoped modes. It times
end-to-end signed dispatch, scoped challenge and approval, authenticated
lookup, signed revocation, catalog inspection, anchored verification and
baseline replay. Dispatch includes reservation, commitment and the upstream
round trip. Catalog inspection includes launching and discovering the real
process. Store the raw samples and environment through the dedicated
WRITWELL_BENCH_REPORT output and record the binary digest and source commit.

## M10 mixed transports and reliability

Use Node.js 24.23.0 and OpenSSL 3. Build the CLI with `cargo build --locked --release -p writwell-cli`. Point `WRITWELL_BINARY` to that absolute executable and set `WRITWELL_BENCHMARK_SOURCE` to the source commit. Run `node integration/mcp/http-campaign.mjs 5 target/m10-windows-campaign.json`. This is five isolated, fully authorized scenarios. Each run includes one observation for each listed operation, real independent effect witnesses, a gateway restart, port release and restart-safe offline analysis. For the mixed transport rows, the client arguments and authorization stages are fixture-specific. In particular the HTTP-to-stdio row includes one-use approval consumption. These are warm owner measurements with separate per-request HTTP connections. Cold owner readiness includes launch, SQLite recovery and discovery. The authenticated catalog timer includes request decoding and list construction. The verification and replay timers include CLI startup and input decoding.

The isolated M10 stage benchmark uses the existing WAL FULL workload. The legacy and scoped workloads reuse the [M9 comparison method](#m9-context-measurements) with the optimized M10 binary. Each has two warmups and ten iterations. See [measured M10 results](results.md#m10-windows-mixed-transport-campaign) for raw reports and exact scope.

## M11 operational campaigns

Use Node 24.23.0 and OpenSSL 3. Build an optimized, locked CLI. Set `WRITWELL_BINARY` to the absolute path of the release executable and `WRITWELL_BENCHMARK_SOURCE` to its full source commit. Run these from the repository root with fresh output paths.

```text
cargo build --locked --release -p writwell-cli
node integration/mcp/operational-benchmark.mjs target/m11-windows-optimized.json 9
node integration/mcp/http-campaign.mjs 10 target/m11-windows-reliability.json
cargo run --locked --release -p writwell-storage --example measure_stages
```

The optimized campaign rotates six pairing orders across nine independently provisioned owners. Each pairing discards two warmups and measures twelve serial calls per owner. Each sample goes through a real normalized policy decision, signed reservation, signed attempt, tool invocation and observed outcome. Stdio uses distinct files in a temporary directory and HTTP fixtures record independent effects. HTTP ingress uses a live loopback listener and HTTPS egress uses configured trust and an authenticated fixture. JSON and SSE are separate workloads. All end-to-end timings include protocol and persistence costs. The measured p95 is the sorted nearest rank `ceil(0.95 × n)`. Report the middle pair average, maximum and range of round medians. Do not compare the earlier M10 five-sample tail statistics directly.

The lifecycle runner retains observed witness counters, readiness and offline analysis outcomes from the existing mixed-transport and M11 HTTPS maintenance regression. It runs a bounded sequence of isolated fixtures and aborts on the first violated assertion. Windows target-process working set and CPU time are sampled with the host process API. SQLite size is the database plus live WAL at two checkpoints. Evidence size is the exported JSON bundle size. Text logs and secrets are excluded from exported measurement data.
