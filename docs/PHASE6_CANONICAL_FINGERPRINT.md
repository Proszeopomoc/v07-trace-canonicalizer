# Phase 6 — V07 canonical ordering and fingerprint

Implemented in Rust:

- structural row labels selected by explicit column indexes;
- iterative child-signature refinement compatible with Python;
- deterministic topological ordering by signature, label and source index;
- adjacent-swap validation against transitive dependencies;
- source-to-canonical arrangement;
- canonical parent positions;
- canonical structural rows;
- SHA-256 canonical fingerprints;
- equivalent reordered traces producing the same fingerprint.

Still disabled:

- sidecar encoding;
- exact V07 archive handling;
- clustering and batch reports;
- production `analyze`, `cluster` and `pack` commands.
