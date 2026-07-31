# Phase 3 — V07 trace parser foundation

This phase ports the input boundary and the minimal trace data model.

Implemented:

- exact splitting of CSV records while preserving `LF`, `CRLF`, `CR` and
  missing final terminators;
- quoted multiline fields and doubled quotes;
- UTF-8 CSV row parsing;
- header and row-width validation;
- `RawRecord`, `Node`, `Trace` and `LoadedCsv`;
- normalized column lookup;
- grouping by `trace_id`;
- detection of non-contiguous trace blocks;
- rejection of empty trace IDs.

Not implemented:

- parent, temporal or resource dependency edges;
- DAG validation;
- canonical topological ordering;
- fingerprints;
- ERDOS V07 sidecar;
- exact archive packing or unpacking;
- production `analyze`, `cluster` or `pack` commands.

The Python implementation tagged `v0.1.0-python-reference` remains
authoritative.
