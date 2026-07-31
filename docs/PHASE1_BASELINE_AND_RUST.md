# Phase 1: reference baseline before the Rust port

## Decision

The Python implementation is the behavioral reference, not the final end-user runtime.
The project will keep one repository and one portable Rust codebase. Native binaries will be built on GitHub-hosted runners for Windows, Linux and macOS.

## Required order

1. Keep the Python reference passing on Ubuntu, Windows and macOS.
2. Freeze deterministic positive and negative trace vectors.
3. Record canonical fingerprints, rejection decisions and byte-exact archive results.
4. Record the first manual benchmark artifacts for the reference commit.
5. Create branch `rust-port`.
6. Port the trace model and importer, then dependency inference, then canonicalization.
7. Require identical Python/Rust fingerprints and rejection decisions.
8. Port the sidecar and exact archive only after canonical parity.
9. Publish native binaries from tagged commits.

## Benchmark interpretation

V07 is primarily evaluated as a trace canonicalizer and analyzer. The main correctness metrics are accepted/rejected trace counts, canonical class count, fingerprints, inferred dependencies and exact restoration. Compression size is reported, but is not the sole product metric.

The benchmark performs one unmeasured warm-up and at least three measured repetitions. The median is the primary time metric. All archives must pass byte-exact restoration.

## Intended native release targets

- Windows x86-64 (`v07trace.exe`)
- Linux x86-64 (`v07trace`)
- macOS Apple Silicon (`v07trace`)
- macOS Intel (`v07trace`) when the release matrix is enabled
- Linux ARM64 later, after x86-64 parity

Do not create a separate repository per operating system.
