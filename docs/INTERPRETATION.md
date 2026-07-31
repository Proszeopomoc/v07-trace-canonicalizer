# Interpreting reports

- `nonidentity_trace_count`: traces whose source order differs from canonical.
- `independent_pair_count`: unordered node pairs that may legally change order.
- `swap_count`: adjacent independent swaps required to reach canonical order.
- `canonical_fingerprint`: SHA-256 of structural labels and canonical parent
  positions.
- `source_order_topological=false`: the input ordering violates inferred
  dependencies and is not canonicalized as an equivalent execution.

A shared fingerprint means equivalent structure under the selected structural
columns and dependency model. It does not prove identical business semantics.
