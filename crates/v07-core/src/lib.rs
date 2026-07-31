#![forbid(unsafe_code)]

//! Rust migration scaffold for V07.
//!
//! This crate does not yet implement trace canonicalization. The Python
//! reference implementation remains authoritative until fingerprint and
//! roundtrip compatibility gates pass.

pub const PYTHON_REFERENCE_TAG: &str = "v0.1.0-python-reference";
pub const ANALYSIS_SCHEMA: &str = "V07_TRACE_ANALYSIS_V1";
pub const CONTAINER_SCHEMA: &str = "V07_TRACE_CONTAINER_V1";
pub const PORT_STATUS: &str = "SCAFFOLD_ONLY";

#[must_use]
pub const fn status() -> &'static str {
    PORT_STATUS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaffold_is_explicitly_non_production() {
        assert_eq!(status(), "SCAFFOLD_ONLY");
        assert_eq!(ANALYSIS_SCHEMA, "V07_TRACE_ANALYSIS_V1");
        assert_eq!(CONTAINER_SCHEMA, "V07_TRACE_CONTAINER_V1");
    }
}
