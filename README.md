# V07 Trace Canonicalizer

[![tests](https://github.com/Proszeopomoc/v07-trace-canonicalizer/actions/workflows/tests.yml/badge.svg)](https://github.com/Proszeopomoc/v07-trace-canonicalizer/actions/workflows/tests.yml)

V07 Trace Canonicalizer analyzes multi-span execution traces as partially
ordered processes. It distinguishes mandatory dependencies from legal changes
of order, assigns deterministic canonical fingerprints, clusters equivalent
executions, and can preserve the original byte stream in a `.v07t` container.

**Repository status:** Python reference implementation `v0.1.0`. The production
port is planned in Rust. The Python version remains the semantic oracle for the
canonicalization rules.

## What V07 is for

Use V07 for:

- AI-agent and multi-agent execution traces;
- workflow and orchestration logs;
- distributed traces with multiple spans per `trace_id`;
- clustering equivalent executions;
- comparing agent or workflow versions;
- detecting anomalous, missing, added, or unnecessarily serialized steps.

V07 is **not** intended for flat singleton-span datasets. It is not positioned
as a universal compressor. Its main product value is normalization and analysis
of behavior under concurrency.

V07 and G123 are separate products. A fixed V07 → G123 pipeline is deliberately
not part of this repository until a validated router can prove that both stages
are useful for a specific dataset.

## Input requirements

CSV must contain:

- `trace_id`;
- `span_id`;
- optional `parent_span_id`;
- optional start/end nanosecond columns;
- optional structural label columns selected by the user.

For exact `pack`, rows belonging to one trace must be contiguous. `analyze` and
`cluster` can read non-contiguous trace groups.

## Windows: run from source today

Python 3.11+ is required by the reference implementation.

```powershell
Set-ExecutionPolicy -Scope Process Bypass -Force
.\START_WINDOWS.ps1
.\RUN_V07TRACE.cmd selftest
.\RUN_V07TRACE.cmd analyze .\examples\traces.csv --structural-cols name,status
.\RUN_V07TRACE.cmd cluster .\examples\traces.csv .\clusters.csv --structural-cols name,status
.\RUN_V07TRACE.cmd compare .\examples\traces.csv T1 T2 --structural-cols name,status
.\RUN_V07TRACE.cmd pack .\examples\traces.csv .\traces.v07t --structural-cols name,status
.\RUN_V07TRACE.cmd unpack .\traces.v07t .\traces.restored.csv
```

## CLI

```text
v07trace analyze INPUT [--independence parent|temporal|strict]
v07trace cluster INPUT OUTPUT.csv
v07trace compare INPUT TRACE_A TRACE_B
v07trace canonicalize INPUT OUTPUT.csv
v07trace pack INPUT OUTPUT.v07t [--codec lzma|zstd|gzip|none]
v07trace unpack INPUT.v07t OUTPUT.csv
v07trace selftest
```

## What the current evidence proves

- byte-exact reconstruction works in the reference implementation;
- differently ordered but structurally equivalent sample traces can receive the
  same canonical fingerprint;
- in the crossover benchmark, the V07 sidecar beat Lehmer coding in 5 of 9
  tested cases, with a best measured advantage of 5.5244%;
- the complete V07+G123 pipeline won 0 of 9 cases against all tested candidates.

Therefore the repository positions V07 as a trace canonicalizer and analyzer,
not as a universal compression claim.

## Semantic safety boundary

A shared fingerprint means equivalence under the selected structural columns
and dependency model. It does **not** prove identical business semantics.

V07 may reorder only operations whose independence is established by the chosen
model. A real race that can change behavior must not be normalized away.

## Production direction: Rust

The target user product is a native `v07trace.exe` / `v07trace` binary written
in Rust. Migration order:

1. freeze the trace model and canonicalization invariants;
2. publish immutable positive and negative test vectors;
3. implement import and DAG validation in Rust;
4. implement deterministic canonical labels and topological ordering;
5. prove fingerprint parity with Python;
6. implement V07 sidecar encode/decode and cross-language roundtrips;
7. publish Windows and Linux binaries through GitHub Releases.

See [`docs/RUST_PORT_PLAN.md`](docs/RUST_PORT_PLAN.md),
[`docs/MODEL.md`](docs/MODEL.md), and [`ROADMAP.md`](ROADMAP.md).

## License

This repository currently uses an evaluation license. Private testing and
research are allowed under its terms. Commercial use and redistribution require
separate permission until the project owner selects a final public license.

<!-- G123-V07-LICENSE-V01:START -->
## License, citation, and collaboration

V07 Trace Canonicalizer is released under the **MIT License**. You may use,
modify, redistribute, and commercially integrate the code under the terms in
[`LICENSE`](LICENSE).

The project name and branding are not licensed for uses that imply endorsement.
See [`TRADEMARKS.md`](TRADEMARKS.md).

For research citation, see [`CITATION.cff`](CITATION.cff). For independent
benchmarks, integrations, research, or commercial engineering collaboration,
see [`COLLABORATION.md`](COLLABORATION.md).
<!-- G123-V07-LICENSE-V01:END -->
