# V07 process model

A trace is a directed acyclic graph. Edges may come from:

1. explicit parent-child relations;
2. non-overlapping time intervals (`temporal` mode);
3. same-resource source-order constraints (`strict` mode).

Two adjacent operations may be swapped only when neither reaches the other in
the transitive closure. The canonical representative is a deterministic
topological ordering prioritized by recursively refined structural labels.

The original source order is represented as a permutation of canonical node
positions. V07 serializes this permutation through the ERDOS V07 normal form.
