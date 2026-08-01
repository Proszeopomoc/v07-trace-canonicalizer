#![forbid(unsafe_code)]

//! Incremental Rust port of V07.
//!
//! Phase 6 adds Python-compatible structural refinement, deterministic
//! canonical topological ordering, adjacent independent swaps and canonical
//! fingerprints. Sidecars, exact archives and production commands remain
//! authoritative in the Python reference implementation.

pub mod canonical;
pub mod csvlex;
pub mod dependency;
pub mod error;
pub mod model;
pub mod parse;

pub use canonical::{canonicalize_trace, CanonicalTrace, CanonicalizationError};
pub use csvlex::{parse_record, split_csv_records, RawRecord};
pub use dependency::{
    build_dependency_graph, build_dependency_graph_with_resources, parse_int_compat,
    DependencyEdge, DependencyGraph, EdgeKind, IndependenceMode, PairCounts,
};
pub use error::TraceParseError;
pub use model::{Node, Trace};
pub use parse::{find_column, group_traces, load_csv, normalize_key, LoadedCsv};

pub const PYTHON_REFERENCE_TAG: &str = "v0.1.0-python-reference";
pub const ANALYSIS_SCHEMA: &str = "V07_TRACE_ANALYSIS_V1";
pub const CONTAINER_SCHEMA: &str = "V07_TRACE_CONTAINER_V1";
pub const PORT_STATUS: &str = "PHASE6_CANONICAL_ORDER_AND_FINGERPRINT";

#[must_use]
pub const fn status() -> &'static str {
    PORT_STATUS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_status_is_explicit() {
        assert_eq!(status(), "PHASE6_CANONICAL_ORDER_AND_FINGERPRINT");
        assert_eq!(ANALYSIS_SCHEMA, "V07_TRACE_ANALYSIS_V1");
        assert_eq!(CONTAINER_SCHEMA, "V07_TRACE_CONTAINER_V1");
    }
}
