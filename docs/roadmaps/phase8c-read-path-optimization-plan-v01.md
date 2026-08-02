# Phase 8C–8D: Read-Path Optimization Plan V01

## Status

- Plan version: `V01`
- Plan date: `2026-08-02`
- Scope: `g123-structured-packer` and `v07-trace-canonicalizer`
- Production behavior change authorized by this plan commit: **No**
- Benchmark and source evidence required before implementation: **Yes**
- Optimization rule: improve performance without changing public behavior, archive format, restored bytes, record semantics, or error behavior.

## 1. Objective

Measure, isolate, optimize, and verify the read paths of G123 and V07.

The work must preserve:

- byte-exact restored output;
- record and field ordering;
- separators and line endings (`LF`, `CRLF`, `CR`);
- quoted-field and escape behavior;
- public API and command behavior;
- accepted and rejected input classes;
- archive/container compatibility;
- deterministic evidence and reproducible benchmark methodology.

No performance claim may be promoted to a production claim until a real large-input end-to-end benchmark is completed.

## 2. Locked evidence and baselines

### Repository heads before Phase 8C0

- G123: `afb3a259755c5ff98460cdf5e28b8f4bea437db6`
- V07: `78933b521a5d77d5effd10dd0e1775338de9b318`

### Phase 8B evidence

- Evidence package SHA-256:
  `B5DC4D2B6A8B217D8A9529975623B586EE7E8A0A04CCCBE2533EC4869B032ACA`
- Case count: `16`
- Target per case: `4 MiB`
- Samples: `7`
- Method: repeated compatibility-fixture replay
- Result class: local apples-to-apples diagnostic baseline
- Large single archive measured: `False`
- Official production throughput claim allowed: `False`

### Phase 8C source audit

- Evidence package SHA-256:
  `D59A70CECE4627B74DEF07F622019D00C73B014D93CD7B429A13FD7EE83C5362`
- Primary target: `v07_core::load_csv`
- Secondary target: `g123_core::restore_supported_archive`
- Production change authorized by source audit: `False`

### Selected measured results

| Engine / case | Python MiB/s | Rust MiB/s | Rust / Python |
|---|---:|---:|---:|
| V07 `csv_record_split` | 7.552 | 205.611 | 27.23× |
| V07 `csv_load` | 4.514 | 1.458 | 0.323× |
| V07 `archive_restore` | 9.590 | 38.736 | 4.04× |
| G123 `raw_archive_restore` | 1.458 | 2.507 | 1.72× |
| G123 `lines_archive_restore` | 1.545 | 4.963 | 3.21× |
| G123 `csv_archive_restore` | 2.396 | 9.162 | 3.82× |
| G123 `jsonl_archive_restore` | 2.414 | 11.278 | 4.67× |

The V07 `load_csv` post-split cost was identified by median subtraction as a diagnostic signal only. It is not a separately timed benchmark case.

## 3. Engineering conclusions

1. `csv_record_split` is not the V07 bottleneck.
2. The V07 regression is after record-boundary detection: field parsing, validation, conversion, allocation, copying, and model construction are candidates.
3. `BufReader` is not an assumed fix for the current in-memory fixture benchmark.
4. G123 container parsing is fast relative to restoration; reconstruction is the secondary optimization area.
5. No optimization may be selected from intuition alone. A separately timed component benchmark is required first.

## 4. Ordered execution plan

### Phase 8C0 — publish and lock this plan

Allowed changes:

- `docs/roadmaps/phase8c-read-path-optimization-plan-v01.md`
- `docs/roadmaps/phase8c-read-path-optimization-plan-v01.json`

Production code changes: `0`.

### Phase 8C1 — V07 component benchmark

Add diagnostic cases without changing `load_csv` behavior:

- `csv_record_split_only`
- `csv_parse_fields_only`
- `csv_model_build_only`
- `csv_validation_only`, when separable without semantic changes
- `csv_load_full`

Required output:

- median wall time;
- operations per sample;
- input and output byte denominators;
- allocation/copy signals where measurable;
- byte/structure equivalence checks;
- exact source SHA and toolchain metadata.

The component benchmark must use the real repository API, not guessed adapters.

### Phase 8C2 — V07 optimization candidates

Inspect and test, in this order:

1. parser construction inside repeated loops;
2. avoidable `String`, `Vec`, `.clone()`, `.to_string()`, and temporary structures;
3. missing capacity reservation;
4. repeated UTF-8 validation or repeated field-boundary parsing;
5. unnecessary copying between parser and model layers;
6. duplicated validation;
7. safe borrowed slices or indexed ranges where lifetime and public API constraints permit them.

Every candidate must be implemented separately or be independently measurable.

### Phase 8C3 — V07 acceptance gates and publication

Mandatory correctness gates:

- all existing tests pass;
- Python compatibility fixtures pass;
- byte-exact archive restoration;
- identical headers, rows, fields, ordering, separators, and line endings;
- identical accepted/rejected malformed-input behavior;
- unchanged public API and archive format;
- no unplanned file changes.

Mandatory performance gates:

- seven-sample median;
- same machine and toolchain for before/after;
- at least two independent benchmark runs;
- `csv_load` must not regress any related V07 case by more than 3%;
- first acceptance target: at least `1.20×` faster than the locked Rust baseline;
- functional target: exceed the Python baseline of `4.514 MiB/s`;
- stretch target: `10 MiB/s` or more, but not required for the first safe merge.

A candidate that is correct but does not meet the minimum performance gate is not merged as an optimization.

### Phase 8D1 — G123 restoration component benchmark

Separately measure:

- container parse;
- codec decode;
- dictionary/token lookup;
- record reconstruction;
- separator insertion;
- line-ending reconstruction;
- output-buffer growth;
- hashing;
- filesystem write in a distinct end-to-end profile.

### Phase 8D2 — G123 optimization candidates

Potential changes must be justified by Phase 8D1 measurements. Candidate areas include:

- output capacity planning;
- batch extension of byte buffers;
- reducing temporary strings and intermediate vectors;
- reducing token and dictionary lookup overhead;
- eliminating repeated scans;
- avoiding redundant copies;
- preserving exact line-ending reconstruction.

### Phase 8E — large-input and codec validation

Only after component improvements:

- one real or deterministically generated large input;
- 100 MiB and 1 GiB profiles where practical;
- raw codec baseline;
- full decode/restore;
- filesystem cold and warm reads reported separately;
- LZMA and Zstandard paths reported separately;
- peak memory and output SHA-256;
- no extrapolation from tiny repeated fixtures to production throughput.

## 5. Branch and commit discipline

Recommended branches:

- `phase8c0-read-path-optimization-plan-v01`
- `phase8c1-v07-load-component-benchmark-v01`
- `phase8c2-v07-load-optimization-v01`
- `phase8d1-g123-restore-component-benchmark-v01`
- `phase8d2-g123-restore-optimization-v01`

Rules:

- plan, benchmark instrumentation, and production optimization remain separate commits and PRs;
- each PR has an exact changed-file allowlist;
- no automatic merge when correctness or performance evidence is missing;
- benchmark failures must not be hidden by changing thresholds after execution;
- rollback must be possible by reverting one optimization commit.

## 6. Evidence required for every optimization PR

- base SHA and head SHA;
- exact changed-file list;
- source diff;
- compiler and toolchain versions;
- operating system and hardware metadata;
- test commands and exit codes;
- before/after raw benchmark JSON;
- median comparison;
- output SHA-256 and structural equivalence;
- regression table for neighboring cases;
- explicit claim classification.

## 7. Claim boundaries

Allowed before large-input validation:

- “diagnostic fixture replay”
- “local reference candidate”
- “GitHub-hosted regression result”
- “measured speedup for the named benchmark case”

Not allowed:

- “SOTA”
- “enterprise-ready because of fixture throughput”
- “production throughput”
- “100–200 MiB/s full restoration” without direct measurement
- interpreting total workflow duration as decoder duration

## 8. Definition of done

Phase 8 optimization is complete only when:

1. V07 `csv_load` no longer loses to the locked Python baseline, or the remaining difference is explained and documented by unavoidable semantics.
2. G123 restoration has separately measured bottlenecks and at least one accepted, regression-safe optimization.
3. Large-input end-to-end codec and filesystem results exist.
4. All optimized outputs remain byte-exact and functionally compatible.
5. Plans, patches, benchmarks, receipts, and claim boundaries are committed and reproducible.
