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

pub fn load_csv(raw: &[u8]) -> Result<LoadedCsv, TraceParseError> {
    let records = split_csv_records(raw)?;

    if records.len() < 2 {
        return Err(TraceParseError::NeedsHeaderAndData);
    }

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
