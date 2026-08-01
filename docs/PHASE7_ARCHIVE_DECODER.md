# Phase 7 — V07 sidecar and exact archive decoder

Implemented in Rust:

- identity sidecars (`I`);
- bounded normal-form sidecars (`N`) with uvarints and ranked factors;
- Python-compatible permutation unranking;
- `V07TRACE1\0` outer framing;
- `V07I1` inner framing;
- canonical-record restoration to original source order;
- exact byte length and SHA-256 validation;
- Python pack → Rust unpack compatibility for `codec=none`.

The committed fixture contains three traces and includes one nonidentity
arrangement encoded as a normal-form sidecar.

Current safety limit:

- ranked factors are decoded with checked `u128`; wider Python big integers
  are rejected explicitly rather than truncated.

Still disabled:

- Rust sidecar encoder;
- Rust `.v07t` archive encoder;
- LZMA, gzip and zstd archive decoding;
- production `pack`, `unpack`, `analyze`, `cluster` and `canonicalize` commands.
