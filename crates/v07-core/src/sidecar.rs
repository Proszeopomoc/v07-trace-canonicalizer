use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidecarDecodeError {
    InvalidTag,
    TruncatedUvarint {
        offset: usize,
    },
    UvarintOverflow {
        offset: usize,
    },
    LengthOverflow {
        offset: usize,
    },
    TruncatedBlob {
        offset: usize,
        declared: usize,
        remaining: usize,
    },
    SizeMismatch {
        expected: usize,
        actual: usize,
    },
    BigIntegerTooWide {
        bytes: usize,
    },
    RankOverflow,
    RankOutsideRange,
    InvalidPermutationPosition {
        position: usize,
        size: usize,
    },
    TrailingBytes {
        count: usize,
    },
}

impl fmt::Display for SidecarDecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTag => formatter.write_str("bad V07 sidecar entry"),
            Self::TruncatedUvarint { offset } => {
                write!(formatter, "truncated uvarint at byte {offset}")
            }
            Self::UvarintOverflow { offset } => {
                write!(formatter, "uvarint does not fit usize at byte {offset}")
            }
            Self::LengthOverflow { offset } => {
                write!(
                    formatter,
                    "blob length overflows address space at byte {offset}"
                )
            }
            Self::TruncatedBlob {
                offset,
                declared,
                remaining,
            } => write!(
                formatter,
                "truncated blob at byte {offset}: declared {declared}, remaining {remaining}"
            ),
            Self::SizeMismatch { expected, actual } => write!(
                formatter,
                "V07 sidecar size mismatch: expected {expected}, got {actual}"
            ),
            Self::BigIntegerTooWide { bytes } => write!(
                formatter,
                "Phase 7 sidecar rank is limited to 128 bits, got {bytes} bytes"
            ),
            Self::RankOverflow => formatter.write_str("sidecar rank arithmetic overflow"),
            Self::RankOutsideRange => formatter.write_str("permutation rank outside range"),
            Self::InvalidPermutationPosition { position, size } => write!(
                formatter,
                "invalid permutation position {position} for size {size}"
            ),
            Self::TrailingBytes { count } => {
                write!(formatter, "V07 sidecar has {count} trailing bytes")
            }
        }
    }
}

impl Error for SidecarDecodeError {}

pub(crate) fn read_uvarint(
    data: &[u8],
    mut position: usize,
) -> Result<(usize, usize), SidecarDecodeError> {
    let start = position;
    let mut value = 0_u128;
    let mut shift = 0_u32;

    loop {
        let byte = *data
            .get(position)
            .ok_or(SidecarDecodeError::TruncatedUvarint { offset: start })?;
        position += 1;

        let part = u128::from(byte & 0x7f)
            .checked_shl(shift)
            .ok_or(SidecarDecodeError::UvarintOverflow { offset: start })?;
        value |= part;

        if byte & 0x80 == 0 {
            if value > usize::MAX as u128 {
                return Err(SidecarDecodeError::UvarintOverflow { offset: start });
            }
            return Ok((value as usize, position));
        }

        shift = shift
            .checked_add(7)
            .ok_or(SidecarDecodeError::UvarintOverflow { offset: start })?;

        if shift >= 128 {
            return Err(SidecarDecodeError::UvarintOverflow { offset: start });
        }
    }
}

pub(crate) fn read_blob(
    data: &[u8],
    position: usize,
) -> Result<(&[u8], usize), SidecarDecodeError> {
    let (size, payload_start) = read_uvarint(data, position)?;
    let end = payload_start
        .checked_add(size)
        .ok_or(SidecarDecodeError::LengthOverflow { offset: position })?;

    if end > data.len() {
        return Err(SidecarDecodeError::TruncatedBlob {
            offset: payload_start,
            declared: size,
            remaining: data.len().saturating_sub(payload_start),
        });
    }

    Ok((&data[payload_start..end], end))
}

fn decode_bigint(blob: &[u8]) -> Result<u128, SidecarDecodeError> {
    if blob.len() > 16 {
        return Err(SidecarDecodeError::BigIntegerTooWide { bytes: blob.len() });
    }

    let mut value = 0_u128;

    for byte in blob {
        value = value
            .checked_mul(256)
            .and_then(|current| current.checked_add(u128::from(*byte)))
            .ok_or(SidecarDecodeError::RankOverflow)?;
    }

    Ok(value)
}

fn permutation_unrank(size: usize, mut rank: u128) -> Result<Vec<usize>, SidecarDecodeError> {
    let mut digits = vec![0usize; size];

    for base in 1..=size {
        let base_value = base as u128;
        digits[size - base] =
            usize::try_from(rank % base_value).map_err(|_| SidecarDecodeError::RankOverflow)?;
        rank /= base_value;
    }

    if rank != 0 {
        return Err(SidecarDecodeError::RankOutsideRange);
    }

    let mut items = (1..=size).collect::<Vec<_>>();
    let mut permutation = Vec::with_capacity(size);

    for digit in digits {
        if digit >= items.len() {
            return Err(SidecarDecodeError::RankOutsideRange);
        }
        permutation.push(items.remove(digit));
    }

    Ok(permutation)
}

fn compose(left: &[usize], right: &[usize]) -> Result<Vec<usize>, SidecarDecodeError> {
    let mut result = Vec::with_capacity(right.len());

    for position in right {
        if *position == 0 || *position > left.len() {
            return Err(SidecarDecodeError::InvalidPermutationPosition {
                position: *position,
                size: left.len(),
            });
        }

        result.push(left[*position - 1]);
    }

    Ok(result)
}

pub fn decode_normal_form(
    blob: &[u8],
    expected_size: usize,
) -> Result<Vec<usize>, SidecarDecodeError> {
    if blob == b"I" {
        return Ok((1..=expected_size).collect());
    }

    if !blob.starts_with(b"N") {
        return Err(SidecarDecodeError::InvalidTag);
    }

    let (size, mut position) = read_uvarint(blob, 1)?;

    if size != expected_size {
        return Err(SidecarDecodeError::SizeMismatch {
            expected: expected_size,
            actual: size,
        });
    }

    let (macro_encoded, next) = read_uvarint(blob, position)?;
    position = next;
    let macro_magnitude = if macro_encoded % 2 == 0 {
        macro_encoded / 2
    } else {
        macro_encoded / 2 + 1
    };

    let (factor_count, next) = read_uvarint(blob, position)?;
    position = next;

    let mut arrangement = (1..=size).collect::<Vec<_>>();

    if macro_magnitude % 2 == 1 {
        arrangement.reverse();
    }

    for _ in 0..factor_count {
        let (rank_blob, next) = read_blob(blob, position)?;
        position = next;
        let factor = permutation_unrank(size, decode_bigint(rank_blob)?)?;
        arrangement = compose(&arrangement, &factor)?;
    }

    if position != blob.len() {
        return Err(SidecarDecodeError::TrailingBytes {
            count: blob.len() - position,
        });
    }

    Ok(arrangement)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_identity() {
        assert_eq!(decode_normal_form(b"I", 4), Ok(vec![1, 2, 3, 4]));
    }

    #[test]
    fn decodes_python_rank_two_factor() {
        let sidecar = b"N\x04\x00\x01\x01\x02";
        assert_eq!(decode_normal_form(sidecar, 4), Ok(vec![1, 3, 2, 4]));
    }
}
