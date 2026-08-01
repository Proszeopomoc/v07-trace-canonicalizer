#![forbid(unsafe_code)]

//! Incremental Rust port of V07.
//!
//! Phase 3 implements exact CSV record splitting, CSV row parsing, the basic
//! trace data model and grouping by trace ID. Dependency inference,
//! canonicalization, fingerprints and exact packing remain authoritative in
//! the Python reference implementation.

pub mod csvlex;
pub mod error;
pub mod model;
pub mod parse;

pub use csvlex::{parse_record, split_csv_records, RawRecord};
pub use error::TraceParseError;
pub use model::{Node, Trace};
pub use parse::{find_column, group_traces, load_csv, normalize_key, LoadedCsv};

pub const PYTHON_REFERENCE_TAG: &str = "v0.1.0-python-reference";
pub const ANALYSIS_SCHEMA: &str = "V07_TRACE_ANALYSIS_V1";
pub const CONTAINER_SCHEMA: &str = "V07_TRACE_CONTAINER_V1";
pub const PORT_STATUS: &str = "PHASE3_TRACE_PARSER_ONLY";

#[must_use]
pub const fn status() -> &'static str {
    PORT_STATUS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_status_is_explicit() {
        assert_eq!(status(), "PHASE3_TRACE_PARSER_ONLY");
        assert_eq!(ANALYSIS_SCHEMA, "V07_TRACE_ANALYSIS_V1");
        assert_eq!(CONTAINER_SCHEMA, "V07_TRACE_CONTAINER_V1");
    }
}
