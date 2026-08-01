use v07_core::{group_traces, load_csv, parse_record, split_csv_records, TraceParseError};

const PYTHON_STYLE_FIXTURE: &[u8] = include_bytes!("fixtures/python_trace_sample.csv");

#[test]
fn preserves_exact_csv_record_bytes() {
    let records = split_csv_records(PYTHON_STYLE_FIXTURE).expect("records must split");
    let restored = records
        .iter()
        .flat_map(|record| record.raw())
        .collect::<Vec<_>>();

    assert_eq!(restored, PYTHON_STYLE_FIXTURE);
    assert_eq!(records[0].terminator, b"\r\n");
    assert_eq!(records[2].terminator, b"\r\n");
    assert!(records[2].body.contains(&b'\n'));
    assert!(records.last().expect("last record").terminator.is_empty());
}

#[test]
fn loads_and_groups_reference_style_trace_csv() {
    let loaded = load_csv(PYTHON_STYLE_FIXTURE).expect("fixture must parse");
    assert_eq!(loaded.header.len(), 6);
    assert_eq!(loaded.nodes.len(), 5);
    assert_eq!(loaded.nodes[1].source_index, 1);
    assert_eq!(loaded.nodes[1].fields[3], "search,\nremote");

    let (traces, contiguous) =
        group_traces(&loaded.header, loaded.nodes).expect("traces must group");

    assert!(contiguous);
    assert_eq!(traces.len(), 2);
    assert_eq!(traces[0].trace_id, "T1");
    assert_eq!(traces[0].nodes.len(), 3);
    assert_eq!(traces[1].trace_id, "T2");
    assert_eq!(traces[1].nodes.len(), 2);
}

#[test]
fn reports_noncontiguous_trace_blocks() {
    let raw = b"trace_id,span_id\nT1,A\nT2,B\nT1,C\n";
    let loaded = load_csv(raw).expect("CSV must parse");
    let (traces, contiguous) =
        group_traces(&loaded.header, loaded.nodes).expect("traces must group");

    assert!(!contiguous);
    assert_eq!(traces.len(), 2);
    assert_eq!(traces[0].nodes.len(), 2);
}

#[test]
fn rejects_wrong_field_count() {
    let error =
        load_csv(b"trace_id,span_id\nT1,A,extra\n").expect_err("wrong field count must fail");

    assert!(matches!(
        error,
        TraceParseError::FieldCount {
            row: 2,
            actual: 3,
            expected: 2
        }
    ));
}

#[test]
fn rejects_unterminated_quoted_field() {
    assert!(matches!(
        split_csv_records(b"a,b\n1,\"broken"),
        Err(TraceParseError::UnterminatedQuotedField)
    ));
}

#[test]
fn one_raw_record_parses_to_one_logical_row() {
    let records = split_csv_records(b"a,b\r\n").expect("record split");
    assert_eq!(
        parse_record(&records[0]).expect("record parse"),
        vec!["a", "b"]
    );
}
