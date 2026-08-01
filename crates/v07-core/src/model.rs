use crate::csvlex::RawRecord;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub source_index: usize,
    pub fields: Vec<String>,
    pub raw_record: RawRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace {
    pub trace_id: String,
    pub nodes: Vec<Node>,
}
