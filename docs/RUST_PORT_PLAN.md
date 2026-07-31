# V07 Rust port plan

## Goal

Deliver a native `v07trace.exe` / `v07trace` binary for deterministic analysis,
clustering, comparison, canonicalization, and exact trace packing without a
Python runtime.

## Non-negotiable invariants

- canonicalization is deterministic;
- only proven-independent operations may exchange order;
- cycles and invalid dependencies fail explicitly;
- fingerprint semantics are versioned;
- byte-exact packed roundtrip remains available;
- a fingerprint never claims more than the selected dependency model supports.

## Target workspace

```text
v07-trace-canonicalizer/
├── reference-python/
├── crates/
│   ├── v07-model/          # Span, Trace, IDs, validation
│   ├── v07-import/         # CSV, JSON, OpenTelemetry adapters
│   ├── v07-graph/          # DAG and reachability
│   ├── v07-core/           # canonical labels and ordering
│   ├── v07-sidecar/        # permutation/generator representation
│   ├── v07-format/         # .v07t framing and integrity
│   └── v07-cli/
├── test-vectors/
└── specification/
```

## Migration stages

### Stage 0 — formalize behavior

- tag `v0.1.0-python-reference`;
- document all tie-break rules;
- freeze fingerprint version `v1`;
- publish positive and negative vectors;
- record expected edges, canonical order, fingerprint, and rejection reason.

### Stage 1 — Rust model and importer

- parse trace/span IDs without lossy normalization;
- validate duplicate IDs and parent references;
- group traces deterministically;
- expose explicit limits for rows, spans, label bytes, and graph size.

### Stage 2 — Rust DAG semantics

- parent mode;
- temporal mode;
- strict same-resource constraints;
- cycle detection;
- reachability and independence checks.

Exit gate: edge sets match Python for every vector.

### Stage 3 — canonicalization parity

- recursive structural labels;
- deterministic topological selection;
- canonical parent positions;
- fingerprint v1.

Exit gate: every expected Python fingerprint matches exactly.

### Stage 4 — sidecar and exact container

- source-order permutation;
- V07 generator representation;
- decode to original order;
- `.v07t` framing, size checks, and SHA-256.

Exit gate: Python↔Rust cross-language roundtrip.

### Stage 5 — user product

- analyze, cluster, compare, canonicalize, pack, unpack;
- JSON and human-readable reports;
- Windows/Linux native releases;
- optional OpenTelemetry JSON importer;
- performance and memory benchmarks.

## Safety tests

The port must include property and fuzz tests for:

- DAG acyclicity;
- permutation inversion;
- canonical idempotence;
- fingerprint stability;
- roundtrip identity;
- no legal swap across reachability;
- bounded parsing of hostile lengths and deeply nested inputs.

## Definition of done for Rust v1

- no Python requirement for end users;
- fingerprint parity with the tagged reference;
- exact `.v07t` compatibility or an explicitly versioned format change;
- Windows and Ubuntu CI PASS;
- native release archives with SHA-256;
- real multi-span corpus validation without overclaiming semantic equivalence.
