# Phase 5 — V07 strict resource graph metrics

Implemented in Rust:

- `parent`, `temporal` and `strict` independence modes;
- resource-signature dependency edges;
- Python-compatible edge precedence and duplicate suppression;
- transitive reachability;
- independent and comparable unordered-pair counts;
- exact comparison with an oracle regenerated from the Python reference.

Still disabled:

- structural canonical ordering;
- canonical fingerprints;
- adjacent-swap canonicalization;
- sidecars and exact archives;
- production `analyze`, `cluster` and `pack` commands.
