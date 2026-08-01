use crate::sidecar::{decode_normal_form, read_blob, read_uvarint, SidecarDecodeError};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fmt;
use std::fmt::Write as _;

pub const ARCHIVE_MAGIC: &[u8; 10] = b"V07TRACE1\0";
pub const INNER_MAGIC: &[u8; 5] = b"V07I1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveDecodeError {
    Sidecar(SidecarDecodeError),
    InvalidMagic,
    InvalidMetadataJson(String),
    MetadataNotObject,
    MissingMetadataField(&'static str),
    InvalidMetadataField(&'static str),
    UnsupportedCodec(String),
    InvalidInnerMagic,
    InnerLengthMismatch { expected: u64, actual: usize },
    InvalidTraceIdUtf8(String),
    InvalidArrangementIndex { index: usize, record_count: usize },
    OuterTrailingBytes { count: usize },
    InnerTrailingBytes { count: usize },
    RestoredLengthMismatch { expected: u64, actual: usize },
    RestoredSha256Mismatch { expected: String, actual: String },
}

impl fmt::Display for ArchiveDecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sidecar(error) => write!(formatter, "sidecar decode failed: {error}"),
            Self::InvalidMagic => formatter.write_str("not a V07 trace archive"),
            Self::InvalidMetadataJson(message) => {
                write!(formatter, "invalid V07 metadata JSON: {message}")
            }
            Self::MetadataNotObject => formatter.write_str("V07 metadata is not an object"),
            Self::MissingMetadataField(field) => {
                write!(formatter, "missing V07 metadata field: {field}")
            }
            Self::InvalidMetadataField(field) => {
                write!(formatter, "invalid V07 metadata field: {field}")
            }
            Self::UnsupportedCodec(codec) => {
                write!(formatter, "Phase 7 supports only codec=none, got {codec}")
            }
            Self::InvalidInnerMagic => formatter.write_str("bad V07 inner payload"),
            Self::InnerLengthMismatch { expected, actual } => write!(
                formatter,
                "V07 inner byte length mismatch: expected {expected}, got {actual}"
            ),
            Self::InvalidTraceIdUtf8(message) => {
                write!(formatter, "invalid trace ID UTF-8: {message}")
            }
            Self::InvalidArrangementIndex {
                index,
                record_count,
            } => write!(
                formatter,
                "arrangement index {index} is outside record count {record_count}"
            ),
            Self::OuterTrailingBytes { count } => {
                write!(formatter, "V07 archive has {count} trailing bytes")
            }
            Self::InnerTrailingBytes { count } => {
                write!(formatter, "V07 inner payload has {count} trailing bytes")
            }
            Self::RestoredLengthMismatch { expected, actual } => write!(
                formatter,
                "restored byte length mismatch: expected {expected}, got {actual}"
            ),
            Self::RestoredSha256Mismatch { expected, actual } => write!(
                formatter,
                "restored SHA-256 mismatch: expected {expected}, got {actual}"
            ),
        }
    }
}

impl Error for ArchiveDecodeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Sidecar(error) => Some(error),
            _ => None,
        }
    }
}

impl From<SidecarDecodeError> for ArchiveDecodeError {
    fn from(error: SidecarDecodeError) -> Self {
        Self::Sidecar(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveMetadataSummary {
    pub schema: String,
    pub version: String,
    pub codec: String,
    pub original_bytes: u64,
    pub original_sha256: String,
    pub inner_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredArchive {
    pub raw: Vec<u8>,
    pub metadata: ArchiveMetadataSummary,
    pub trace_count: usize,
}

fn required_string(
    object: &Map<String, Value>,
    key: &'static str,
) -> Result<String, ArchiveDecodeError> {
    object
        .get(key)
        .ok_or(ArchiveDecodeError::MissingMetadataField(key))?
        .as_str()
        .map(ToOwned::to_owned)
        .ok_or(ArchiveDecodeError::InvalidMetadataField(key))
}

fn required_u64(object: &Map<String, Value>, key: &'static str) -> Result<u64, ArchiveDecodeError> {
    object
        .get(key)
        .ok_or(ArchiveDecodeError::MissingMetadataField(key))?
        .as_u64()
        .ok_or(ArchiveDecodeError::InvalidMetadataField(key))
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut output = String::with_capacity(64);

    for byte in digest {
        write!(&mut output, "{byte:02x}").expect("writing to a String cannot fail");
    }

    output
}

pub fn restore_python_archive(blob: &[u8]) -> Result<RestoredArchive, ArchiveDecodeError> {
    if !blob.starts_with(ARCHIVE_MAGIC) {
        return Err(ArchiveDecodeError::InvalidMagic);
    }

    let (metadata_blob, position) = read_blob(blob, ARCHIVE_MAGIC.len())?;
    let (payload, position) = read_blob(blob, position)?;

    if position != blob.len() {
        return Err(ArchiveDecodeError::OuterTrailingBytes {
            count: blob.len() - position,
        });
    }

    let metadata_value: Value = serde_json::from_slice(metadata_blob)
        .map_err(|error| ArchiveDecodeError::InvalidMetadataJson(error.to_string()))?;
    let object = metadata_value
        .as_object()
        .ok_or(ArchiveDecodeError::MetadataNotObject)?;
    let metadata = ArchiveMetadataSummary {
        schema: required_string(object, "schema")?,
        version: required_string(object, "version")?,
        codec: required_string(object, "codec")?,
        original_bytes: required_u64(object, "original_bytes")?,
        original_sha256: required_string(object, "original_sha256")?,
        inner_bytes: required_u64(object, "inner_bytes")?,
    };

    if metadata.codec != "none" {
        return Err(ArchiveDecodeError::UnsupportedCodec(metadata.codec));
    }

    if payload.len() as u64 != metadata.inner_bytes {
        return Err(ArchiveDecodeError::InnerLengthMismatch {
            expected: metadata.inner_bytes,
            actual: payload.len(),
        });
    }

    if !payload.starts_with(INNER_MAGIC) {
        return Err(ArchiveDecodeError::InvalidInnerMagic);
    }

    let (header_raw, mut inner_position) = read_blob(payload, INNER_MAGIC.len())?;
    let (trace_count, next) = read_uvarint(payload, inner_position)?;
    inner_position = next;

    let mut output = Vec::new();
    output.extend_from_slice(header_raw);

    for _ in 0..trace_count {
        let (trace_id, next) = read_blob(payload, inner_position)?;
        inner_position = next;
        std::str::from_utf8(trace_id)
            .map_err(|error| ArchiveDecodeError::InvalidTraceIdUtf8(error.to_string()))?;

        let (record_count, next) = read_uvarint(payload, inner_position)?;
        inner_position = next;
        let mut canonical_records = Vec::with_capacity(record_count);

        for _ in 0..record_count {
            let (record, next) = read_blob(payload, inner_position)?;
            canonical_records.push(record.to_vec());
            inner_position = next;
        }

        let (sidecar, next) = read_blob(payload, inner_position)?;
        inner_position = next;
        let arrangement = decode_normal_form(sidecar, record_count)?;

        for index in arrangement {
            if index == 0 || index > record_count {
                return Err(ArchiveDecodeError::InvalidArrangementIndex {
                    index,
                    record_count,
                });
            }

            output.extend_from_slice(&canonical_records[index - 1]);
        }
    }

    if inner_position != payload.len() {
        return Err(ArchiveDecodeError::InnerTrailingBytes {
            count: payload.len() - inner_position,
        });
    }

    if output.len() as u64 != metadata.original_bytes {
        return Err(ArchiveDecodeError::RestoredLengthMismatch {
            expected: metadata.original_bytes,
            actual: output.len(),
        });
    }

    let actual_sha256 = sha256_hex(&output);

    if actual_sha256 != metadata.original_sha256 {
        return Err(ArchiveDecodeError::RestoredSha256Mismatch {
            expected: metadata.original_sha256,
            actual: actual_sha256,
        });
    }

    Ok(RestoredArchive {
        raw: output,
        metadata,
        trace_count,
    })
}
