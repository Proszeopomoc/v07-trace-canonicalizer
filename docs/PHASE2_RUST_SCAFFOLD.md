# Phase 2 — Rust scaffold

Status: **SCAFFOLD_ONLY**

This branch introduces a pinned Rust workspace and cross-platform CI. It does
not claim that the V07 algorithm has been ported.

The Python implementation tagged 0.1.0-python-reference remains the source
of truth. The Ubuntu GitHub Actions benchmark copied under aselines/ is the
frozen performance and correctness reference for this migration stage.

## Non-negotiable rules

- No algorithmic rewrite hidden inside a performance optimization.
- No native command is enabled before its cross-language compatibility test.
- No approximate equality for restored bytes or canonical fingerprints.
- No replacement of the Python reference until Windows, Linux and macOS CI pass.
- Benchmark numbers are compared only within equivalent corpora and settings.

## Port order

1. Port the Span/Trace data model and CSV lexer.
2. Match Python accepted/rejected trace decisions.
3. Match parent, temporal and resource dependency edges.
4. Match canonical fingerprints on positive and negative vectors.
5. Match sidecar decoding and byte-exact roundtrip.
6. Enable `analyze`, `cluster` and `pack` only after compatibility PASS.
7. Compression remains secondary to semantic equivalence correctness.

## Current native CLI

Only these commands exist:

- ersion
- selftest

All production commands remain intentionally unavailable.