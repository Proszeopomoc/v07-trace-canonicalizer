#![forbid(unsafe_code)]

//! Incremental Rust port of V07.
//!
//! Phase 4 adds parent and temporal dependency inference plus deterministic
//! DAG validation. Canonical ordering, fingerprints, sidecars and exact
//! archive handling remain authoritative in the Python reference.

pub mod csvlex;
pub mod dependency;
pub mod error;
pub mod model;
pub mod parse;

pub use csvlex::{parse_record, split_csv_records, RawRecord};
pub use dependency::{
    build_dependency_graph, parse_int_compat, DependencyEdge, DependencyGraph, EdgeKind,
    IndependenceMode,
};
pub use error::TraceParseError;
pub use model::{Node, Trace};
pub use parse::{find_column, group_traces, load_csv, normalize_key, LoadedCsv};

pub const PYTHON_REFERENCE_TAG: &str = "v0.1.0-python-reference";
pub const ANALYSIS_SCHEMA: &str = "V07_TRACE_ANALYSIS_V1";
pub const CONTAINER_SCHEMA: &str = "V07_TRACE_CONTAINER_V1";
pub const PORT_STATUS: &str = "PHASE4_DEPENDENCY_GRAPH_ONLY";

#[must_use]
pub const fn status() -> &'static str {
    PORT_STATUS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_status_is_explicit() {
        assert_eq!(status(), "PHASE4_DEPENDENCY_GRAPH_ONLY");
        assert_eq!(ANALYSIS_SCHEMA, "V07_TRACE_ANALYSIS_V1");
        assert_eq!(CONTAINER_SCHEMA, "V07_TRACE_CONTAINER_V1");
    }
}
