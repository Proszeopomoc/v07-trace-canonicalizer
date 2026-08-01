# Production Performance Roadmap

## Purpose

This file is the repository-owned performance and productionization plan.
It is intentionally committed to Git so that future work, agents, reviews,
benchmarks, and releases use the same source of truth.

The Python implementation remains the readable compatibility oracle.
The Rust implementation is the production engine.

The historical Python reference throughput reported by the project is:

- encode: approximately 2.7 MiB/s;
- decode: approximately 23 MiB/s.

Those values are compatibility baselines, not acceptable production targets.
No production-readiness claim may use the Python reference throughput as the
final engine result.

## Non-negotiable invariants

Every optimization must preserve all applicable properties:

- byte-exact round-trip;
- Python-to-Rust compatibility;
- Rust-to-Python compatibility after Rust encoders exist;
- deterministic output;
- unchanged canonical fingerprints where applicable;
- malformed-input rejection;
- Windows, Linux, and macOS compatibility;
- bounded memory behavior;
- no silent integer truncation;
- no performance claim without a reproducible benchmark receipt.

A faster implementation that changes semantics, archive compatibility,
canonical order, restored bytes, or validation behavior is a regression.

## Roadmap order

### Phase 8 — Rust native throughput baseline

Measure the current Rust implementation before adding more production
features. Separate the cost of:

- file input;
- header and metadata parsing;
- transform or sidecar decoding;
- data reconstruction;
- SHA-256 verification;
- file output.

Required corpora:

- approximately 100 MiB;
- approximately 1 GiB;
- many small files;
- one large file;
- realistic structured data;
- adversarial or malformed inputs kept outside throughput totals.

Required metrics:

- MiB/s single-thread;
- MiB/s all-core where parallelism is valid;
- wall-clock time;
- peak resident memory;
- allocation count or an equivalent allocation profile;
- input and output byte counts;
- input and output SHA-256;
- compression ratio where applicable;
- CPU model, core count, RAM, OS, compiler, Rust version, and timestamp.

Phase 8 must freeze a benchmark corpus manifest and a baseline receipt.
Later phases must compare against the same corpus.

### Phase 9 — Exact Rust encoders

Implement the missing native Rust encoding paths before judging final encode
performance.

Compatibility matrix required for each supported path:

- Python encode -> Rust decode;
- Rust encode -> Python decode;
- Rust encode -> Rust decode;
- restored bytes and SHA-256 match;
- malformed and truncated archives are rejected.

The first encoder version prioritizes correctness and deterministic format
compatibility. Performance optimization follows only after the exact encoder
exists and is locked by tests.

### Phase 10 — Hot-path optimization

Optimize measured bottlenecks only. Preferred safe techniques include:

- preallocated output buffers;
- buffered input and output;
- byte slices instead of unnecessary UTF-8 `String` allocation;
- removal of redundant copies;
- direct decode into destination buffers;
- stable interning of repeated values;
- arrays or indexed vectors in hot paths where ordering remains explicit;
- combined reconstruction and checksum updates;
- block processing for large files;
- parallelism only across independent units;
- SIMD scanning when benchmark evidence justifies it.

Do not parallelize operations whose execution order defines a dictionary,
canonical order, permutation rank, archive layout, or fingerprint unless the
merge step is explicitly deterministic.

### Phase 11 — Codecs and production CLI

Add supported native codecs and production commands only after exact native
paths and performance baselines exist.

Requirements:

- explicit format and codec capability reporting;
- streaming or bounded-chunk behavior for large inputs;
- atomic output replacement;
- clear unsupported-format errors;
- stable exit codes;
- machine-readable receipts;
- no partial output presented as success;
- production commands remain disabled until their complete gate is green.

### Phase 12 — Large-scale benchmark and release

Run controlled 100 MiB and 1 GiB benchmarks on all supported operating
systems. Produce signed or hashed release evidence containing:

- source commit;
- binary hash;
- benchmark corpus hash;
- exact command line;
- hardware and software environment;
- throughput and memory metrics;
- compatibility results;
- known limitations.

Only Phase 12 may promote the Rust CLI from experimental to production-ready.

## Performance policy

The project does not promise a universal fixed throughput before Phase 8
measures the actual Rust paths.

The release objective is:

- a material multi-fold improvement over the Python oracle on the same
  hardware;
- tens to hundreds of MiB/s depending on transform complexity;
- no semantic or compatibility regression to obtain speed.

Raw and line-oriented paths are expected to have the highest throughput.
CSV, JSONL, graph canonicalization, and permutation work may have lower
throughput because they perform more semantic processing.

Concrete minimum release thresholds must be committed after Phase 8 as a
versioned benchmark lock, not invented retrospectively.

## Mandatory optimization gate

Every optimization pull request must report:

```text
BYTE_EXACT_ROUNDTRIP=PASS
PYTHON_TO_RUST_COMPATIBILITY=PASS
RUST_TO_PYTHON_COMPATIBILITY=PASS_OR_NOT_YET_APPLICABLE
DETERMINISTIC_OUTPUT=PASS
CANONICAL_FINGERPRINT_UNCHANGED=PASS_OR_NOT_APPLICABLE
MALFORMED_INPUT_TESTS=PASS
WINDOWS=PASS
LINUX=PASS
MACOS=PASS
MEMORY_LIMIT=PASS
PERFORMANCE_REGRESSION=False
```

A performance result without these gates is diagnostic only and cannot be
used as a release claim.

## Benchmark integrity

Do not compare unlike workloads. Each comparison must use:

- the same input bytes;
- the same checksum policy;
- the same file-system inclusion or exclusion policy;
- the same thread count;
- the same warm/cold-cache declaration;
- the same hardware;
- the same success criteria.

Small compatibility fixtures are not throughput benchmarks.

## V07-specific execution plan

### Current Rust-compatible paths after Phase 7

- CSV parsing with source-byte preservation;
- dependency graph construction;
- parent, temporal, and strict resource edges;
- transitive reachability and graph metrics;
- deterministic canonical topological order;
- canonical structural rows and SHA-256 fingerprint;
- identity and normal-form sidecar decoding;
- Python `.v07t` archive decoding;
- exact source-order CSV reconstruction.

### Phase 8 V07 measurements

Report both byte throughput and semantic throughput:

- MiB/s;
- traces per second;
- spans per second;
- edges per second;
- canonicalization time;
- sidecar decode time;
- permutation unranking time;
- CSV reconstruction time;
- checksum-only overhead;
- peak memory by trace-size distribution.

Benchmark small, medium, and large traces separately. A single MiB/s number
is insufficient for graph workloads.

### Phase 9 V07 encoders

Implement in this order:

1. deterministic source-to-canonical arrangement;
2. identity sidecar encoder;
3. normal-form sidecar encoder;
4. permutation ranking compatible with the Python representation;
5. V07I1 writer;
6. outer `.v07t` archive writer.

Python arbitrary-precision ranks must not be silently truncated. Rust must
either support the required range or reject it explicitly with a tested
error.

### Phase 10 V07 optimization priorities

- use indexed vectors for graph nodes and edges where source identity remains
  explicit;
- avoid rebuilding reachability data unnecessarily;
- cache deterministic structural signatures;
- reuse buffers across traces;
- parallelize independent traces, never the ordering decisions inside one
  trace unless deterministic merge semantics are proven;
- keep canonical order and fingerprint unchanged;
- keep sidecar and exact reconstruction compatibility unchanged.

### Phase 11 V07 codecs and CLI

Add compressed archive payloads only after the uncompressed exact writer is
locked. Prioritize the codecs supported by the reference implementation and
measure codec time separately from canonicalization.

Planned production commands:

- `v07trace analyze`;
- `v07trace canonicalize`;
- `v07trace pack`;
- `v07trace unpack`;
- `v07trace verify`;
- `v07trace cluster`;
- `v07trace benchmark`.

Each command must emit deterministic machine-readable evidence and must not
report success when a trace was rejected or only partially reconstructed.

## V07 completion definition

V07 is production-ready only when:

- Rust can encode and decode identity and nonidentity sidecars;
- Rust can write and restore exact `.v07t` archives;
- canonical fingerprints remain stable across supported platforms;
- large trace sets have bounded and measured memory behavior;
- production CLI commands are enabled;
- benchmark and release evidence includes both byte and graph metrics;
- Python remains an independent oracle rather than the production hot path.
