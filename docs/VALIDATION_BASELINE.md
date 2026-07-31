# V07 validation baseline

This document defines the current evidence and the compatibility targets for the
Rust port.

## Functional baseline

The reference implementation has demonstrated:

- byte-exact `.v07t` pack/unpack on its supported CSV input;
- equivalent sample traces with different legal orderings receiving the same
  canonical fingerprint;
- non-equivalent negative examples remaining separated;
- preservation of original order through the sidecar.

## Compression-side evidence

In the V05 crossover benchmark:

- V07 beat Lehmer sidecar coding in `5/9` tested cases;
- best V07 advantage over Lehmer: `5.524441354%`;
- complete V07+G123 pipeline wins against all candidates: `0/9`.

This supports V07 as a specialized representation of legal reordering in some
profiles. It does not support a universal compressor claim.

## Semantic acceptance criteria

A Rust port must preserve:

1. identical parsing of IDs and selected structural columns;
2. identical dependency edges for the same mode;
3. identical rejection of cycles and invalid parents;
4. identical canonical labels and tie-breaking;
5. identical canonical fingerprints;
6. byte-exact reconstruction for packed inputs;
7. separation of traces that differ in mandatory structure.

## Required vector classes

- identical source order;
- one legal adjacent swap;
- many independent branches;
- parent-child chain with no legal swaps;
- same labels but different parent graph;
- cycle input;
- missing parent input;
- duplicate span ID;
- temporal overlap boundary cases;
- same-resource strict-order cases;
- non-contiguous trace groups for analysis;
- contiguous groups for exact packing.
