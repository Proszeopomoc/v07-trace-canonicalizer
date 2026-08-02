use crate::csvlex::{parse_record, split_csv_records};
use crate::error::TraceParseError;
use crate::model::{Node, Trace};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedCsv {
    pub header_raw: Vec<u8>,
    pub header: Vec<String>,
    pub nodes: Vec<Node>,
}

#[must_use]
pub fn normalize_key(text: &str) -> String {
    text.chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn find_column(
    header: &[String],
    names: &[&str],
    required: bool,
) -> Result<Option<usize>, TraceParseError> {
    let wanted = names
        .iter()
        .map(|name| normalize_key(name))
        .collect::<HashSet<_>>();

    for (index, name) in header.iter().enumerate() {
        if wanted.contains(&normalize_key(name)) {
            return Ok(Some(index));
        }
    }

    if required {
        return Err(TraceParseError::MissingRequiredColumn {
            names: names.iter().map(|name| (*name).to_owned()).collect(),
        });
    }

    Ok(None)
}

fn is_fast_path_compatible_record_body(body: &[u8]) -> bool {
    if body.is_empty() {
        return false;
    }

    let mut index = 0_usize;
    let mut at_field_start = true;
    let mut in_quoted_field = false;
    let mut after_quoted_field = false;

    while index < body.len() {
        let byte = body[index];

        if in_quoted_field {
            if byte == b'"' {
                if index + 1 < body.len() && body[index + 1] == b'"' {
                    index += 2;
                    continue;
                }

                in_quoted_field = false;
                after_quoted_field = true;
            }

            index += 1;
            continue;
        }

        if after_quoted_field {
            if byte != b',' {
                return false;
            }

            after_quoted_field = false;
            at_field_start = true;
            index += 1;
            continue;
        }

        if at_field_start {
            match byte {
                b'"' => {
                    in_quoted_field = true;
                    at_field_start = false;
                }
                b',' => {}
                b'\r' | b'\n' => return false,
                _ => at_field_start = false,
            }
        } else {
            match byte {
                b',' => at_field_start = true,
                b'"' | b'\r' | b'\n' => return false,
                _ => {}
            }
        }

        index += 1;
    }

    !in_quoted_field
}

fn load_csv_per_record(
    records: Vec<crate::csvlex::RawRecord>,
) -> Result<LoadedCsv, TraceParseError> {
    let header_record = &records[0];
    let header_raw = header_record.raw();
    let header = parse_record(header_record)?;
    let mut nodes = Vec::with_capacity(records.len() - 1);

    for (index, record) in records.into_iter().skip(1).enumerate() {
        let fields = parse_record(&record)?;

        if fields.len() != header.len() {
            return Err(TraceParseError::FieldCount {
                row: index + 2,
                actual: fields.len(),
                expected: header.len(),
            });
        }

        nodes.push(Node {
            source_index: index,
            fields,
            raw_record: record,
        });
    }

    Ok(LoadedCsv {
        header_raw,
        header,
        nodes,
    })
}

pub fn load_csv(raw: &[u8]) -> Result<LoadedCsv, TraceParseError> {
    let records = split_csv_records(raw)?;

    if records.len() < 2 {
        return Err(TraceParseError::NeedsHeaderAndData);
    }

    // The whole-file parser is only equivalent to the historical per-record
    // parser for canonical standalone record bodies. Empty logical records and
    // non-canonical quote placement can be skipped or reinterpreted by a
    // whole-file csv::Reader even when the logical row count happens to match.
    //
    // Keep those inputs on the locked per-record implementation so the exact
    // Result, including LogicalRowCount, Csv, InvalidUtf8, and FieldCount
    // variants and messages, remains unchanged.
    if records
        .iter()
        .any(|record| !is_fast_path_compatible_record_body(&record.body))
    {
        return load_csv_per_record(records);
    }

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(raw);

    let parsed_rows = match reader.records().collect::<Result<Vec<_>, _>>() {
        Ok(rows) if rows.len() == records.len() => rows,
        Ok(_) | Err(_) => return load_csv_per_record(records),
    };

    let header_raw = records[0].raw();
    let mut parsed_iter = parsed_rows.into_iter();
    let header = parsed_iter
        .next()
        .expect("record count was checked before parsing")
        .iter()
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();
    let mut nodes = Vec::with_capacity(records.len() - 1);

    for (index, (record, parsed)) in records.into_iter().skip(1).zip(parsed_iter).enumerate() {
        let fields = parsed.iter().map(ToOwned::to_owned).collect::<Vec<_>>();

        if fields.len() != header.len() {
            return Err(TraceParseError::FieldCount {
                row: index + 2,
                actual: fields.len(),
                expected: header.len(),
            });
        }

        nodes.push(Node {
            source_index: index,
            fields,
            raw_record: record,
        });
    }

    Ok(LoadedCsv {
        header_raw,
        header,
        nodes,
    })
}

pub fn group_traces(
    header: &[String],
    rows: Vec<Node>,
) -> Result<(Vec<Trace>, bool), TraceParseError> {
    let trace_column = find_column(header, &["trace_id", "traceid"], true)?
        .expect("required column lookup must return an index");

    let mut traces = Vec::<Trace>::new();
    let mut positions = HashMap::<String, usize>::new();
    let mut seen_closed = HashSet::<String>::new();
    let mut current: Option<String> = None;
    let mut contiguous = true;

    for node in rows {
        let trace_id = node.fields[trace_column].trim().to_owned();

        if trace_id.is_empty() {
            return Err(TraceParseError::EmptyTraceId {
                source_index: node.source_index,
            });
        }

        if current.as_deref() != Some(trace_id.as_str()) {
            if seen_closed.contains(&trace_id) {
                contiguous = false;
            }

            if let Some(previous) = current.replace(trace_id.clone()) {
                seen_closed.insert(previous);
            }
        }

        if let Some(position) = positions.get(&trace_id).copied() {
            traces[position].nodes.push(node);
        } else {
            let position = traces.len();
            positions.insert(trace_id.clone(), position);
            traces.push(Trace {
                trace_id,
                nodes: vec![node],
            });
        }
    }

    Ok((traces, contiguous))
}
