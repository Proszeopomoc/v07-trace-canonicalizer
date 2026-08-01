use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraceParseError {
    UnterminatedQuotedField,
    InvalidUtf8(String),
    Csv(String),
    LogicalRowCount(usize),
    NeedsHeaderAndData,
    FieldCount {
        row: usize,
        actual: usize,
        expected: usize,
    },
    MissingRequiredColumn {
        names: Vec<String>,
    },
    EmptyTraceId {
        source_index: usize,
    },
    InvalidColumnIndex {
        index: usize,
        column_count: usize,
    },
}

impl fmt::Display for TraceParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnterminatedQuotedField => formatter.write_str("unterminated quoted CSV field"),
            Self::InvalidUtf8(message) => write!(formatter, "invalid UTF-8: {message}"),
            Self::Csv(message) => write!(formatter, "CSV parse error: {message}"),
            Self::LogicalRowCount(count) => write!(
                formatter,
                "one raw CSV record parsed to {count} logical rows instead of one"
            ),
            Self::NeedsHeaderAndData => {
                formatter.write_str("CSV needs a header and at least one data row")
            }
            Self::FieldCount {
                row,
                actual,
                expected,
            } => write!(
                formatter,
                "row {row} has {actual} fields; expected {expected}"
            ),
            Self::MissingRequiredColumn { names } => write!(
                formatter,
                "missing required column; expected one of {names:?}"
            ),
            Self::EmptyTraceId { source_index } => {
                write!(
                    formatter,
                    "empty trace_id at source row index {source_index}"
                )
            }
            Self::InvalidColumnIndex {
                index,
                column_count,
            } => write!(
                formatter,
                "column index {index} is outside header width {column_count}"
            ),
        }
    }
}

impl Error for TraceParseError {}
