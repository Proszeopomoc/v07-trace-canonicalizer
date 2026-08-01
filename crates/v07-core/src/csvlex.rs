use crate::error::TraceParseError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawRecord {
    pub body: Vec<u8>,
    pub terminator: Vec<u8>,
}

impl RawRecord {
    #[must_use]
    pub fn raw(&self) -> Vec<u8> {
        let mut output = Vec::with_capacity(self.body.len() + self.terminator.len());
        output.extend_from_slice(&self.body);
        output.extend_from_slice(&self.terminator);
        output
    }
}

pub fn split_csv_records(raw: &[u8]) -> Result<Vec<RawRecord>, TraceParseError> {
    let mut records = Vec::new();
    let mut start = 0_usize;
    let mut index = 0_usize;
    let mut quoted = false;

    while index < raw.len() {
        let byte = raw[index];

        if byte == b'"' {
            if quoted && index + 1 < raw.len() && raw[index + 1] == b'"' {
                index += 2;
                continue;
            }
            quoted = !quoted;
            index += 1;
            continue;
        }

        if !quoted && matches!(byte, b'\n' | b'\r') {
            if byte == b'\r' && index + 1 < raw.len() && raw[index + 1] == b'\n' {
                records.push(RawRecord {
                    body: raw[start..index].to_vec(),
                    terminator: b"\r\n".to_vec(),
                });
                index += 2;
            } else {
                records.push(RawRecord {
                    body: raw[start..index].to_vec(),
                    terminator: vec![byte],
                });
                index += 1;
            }
            start = index;
            continue;
        }

        index += 1;
    }

    if quoted {
        return Err(TraceParseError::UnterminatedQuotedField);
    }

    if start < raw.len() || records.is_empty() {
        records.push(RawRecord {
            body: raw[start..].to_vec(),
            terminator: Vec::new(),
        });
    }

    Ok(records)
}

pub fn parse_record(record: &RawRecord) -> Result<Vec<String>, TraceParseError> {
    let text = std::str::from_utf8(&record.body)
        .map_err(|error| TraceParseError::InvalidUtf8(error.to_string()))?;

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(false)
        .from_reader(text.as_bytes());

    let rows = reader
        .records()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| TraceParseError::Csv(error.to_string()))?;

    if rows.len() != 1 {
        return Err(TraceParseError::LogicalRowCount(rows.len()));
    }

    Ok(rows[0].iter().map(ToOwned::to_owned).collect())
}
