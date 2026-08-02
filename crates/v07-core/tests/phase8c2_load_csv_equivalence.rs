use v07_core::{load_csv, parse_record, split_csv_records, LoadedCsv, Node, TraceParseError};

const REPOSITORY_FIXTURES: &[(&str, &[u8])] = &[
    (
        "python_v07_expected",
        include_bytes!("fixtures/python_v07_expected.csv.bin"),
    ),
    (
        "python_canonical_cases",
        include_bytes!("fixtures/python_canonical_cases.csv"),
    ),
    (
        "python_dependency_cases",
        include_bytes!("fixtures/python_dependency_cases.csv"),
    ),
    (
        "python_strict_resource_cases",
        include_bytes!("fixtures/python_strict_resource_cases.csv"),
    ),
    (
        "python_trace_sample",
        include_bytes!("fixtures/python_trace_sample.csv"),
    ),
];

fn baseline_load_csv(raw: &[u8]) -> Result<LoadedCsv, TraceParseError> {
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

fn assert_equivalent(raw: &[u8], label: &str) {
    let baseline = baseline_load_csv(raw);
    let optimized = load_csv(raw);

    assert_eq!(
        baseline, optimized,
        "Phase 8C2 changed load_csv behavior for {label}; raw={raw:?}"
    );
}

fn encode_field(field: &str) -> String {
    if field
        .as_bytes()
        .iter()
        .any(|byte| matches!(byte, b',' | b'"' | b'\r' | b'\n'))
    {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_owned()
    }
}

fn generated_valid_csv(seed: usize) -> Vec<u8> {
    const TERMINATORS: [&str; 3] = ["\n", "\r\n", "\r"];
    const NAMES: [&str; 12] = [
        "plain",
        "comma,value",
        "quote\"value",
        "line\nvalue",
        "carriage\rvalue",
        "crlf\r\nvalue",
        "",
        "Zażółć gęślą jaźń",
        "東京",
        "emoji-🙂",
        " leading",
        "trailing ",
    ];

    let terminator = TERMINATORS[seed % TERMINATORS.len()];
    let row_count = 1 + (seed % 8);
    let include_final_terminator = (seed / 3) % 2 == 0;
    let mut lines = Vec::with_capacity(row_count + 1);
    lines.push(String::from("trace_id,span_id,parent_span_id,name"));

    for row in 0..row_count {
        let trace = format!("T{}", 1 + ((seed + row) % 5));
        let span = format!("S{seed}_{row}");
        let parent = if row == 0 {
            String::new()
        } else {
            format!("S{seed}_{}", row - 1)
        };
        let name = NAMES[(seed * 7 + row * 5) % NAMES.len()];
        lines.push(
            [trace, span, parent, name.to_owned()]
                .iter()
                .map(|field| encode_field(field))
                .collect::<Vec<_>>()
                .join(","),
        );
    }

    let mut raw = lines.join(terminator).into_bytes();
    if include_final_terminator {
        raw.extend_from_slice(terminator.as_bytes());
    }
    raw
}

#[test]
fn phase8c2_matches_all_repository_fixtures() {
    for (name, raw) in REPOSITORY_FIXTURES {
        assert_equivalent(raw, name);
    }
}

#[test]
fn phase8c2_matches_directed_edge_and_error_cases() {
    let cases: &[(&str, &[u8])] = &[
        ("empty", b""),
        ("one_empty_record", b"\n"),
        ("two_empty_records", b"\n\n"),
        ("header_only_lf", b"a,b\n"),
        ("header_only_crlf", b"a,b\r\n"),
        ("header_only_cr", b"a,b\r"),
        ("empty_header", b"\n1,2\n"),
        ("empty_data", b"a,b\n\n"),
        ("empty_middle", b"a,b\n1,2\n\n3,4\n"),
        ("short_row_2", b"a,b\n1\n"),
        ("long_row_2", b"a,b\n1,2,3\n"),
        ("short_row_3", b"a,b\n1,2\n3\n"),
        ("long_row_3", b"a,b\n1,2\n3,4,5\n"),
        ("quoted_comma", b"a,b\n1,\"x,y\"\n"),
        ("escaped_quote", b"a,b\n1,\"x\"\"y\"\n"),
        ("quoted_lf", b"a,b\n1,\"x\ny\"\n"),
        ("quoted_cr", b"a,b\r1,\"x\ry\"\r"),
        ("quoted_crlf", b"a,b\r\n1,\"x\r\ny\"\r\n"),
        ("mixed_terminators", b"a,b\r\n1,2\n3,4\r5,6"),
        ("single_column", b"a\n1\n2\n"),
        ("empty_fields", b"a,b,c\n,,\n"),
        ("whitespace_record", b"a,b\n   \n"),
        ("bom_header", b"\xef\xbb\xbftrace_id,name\nT1,x\n"),
        ("unterminated_header_quote", b"\"a,b\n1,2\n"),
        ("unterminated_data_quote", b"a,b\n1,\"x\n"),
        ("quote_in_unquoted_field", b"a,b\n1,x\"y\n"),
        ("trailing_comma", b"a,b\n1,2,\n"),
        ("only_commas", b"a,b\n,\n"),
        ("quoted_empty", b"a,b\n1,\"\"\n"),
        ("null_byte", b"a,b\n1,\0\n"),
        ("empty_record_before_noncanonical_quote_state", b"\ra\"\r\""),
        ("blank_before_invalid_utf8", b"a,b\n\n\xff,2\n"),
        ("invalid_utf8_before_blank", b"a,b\n\xff,2\n\n"),
    ];

    for (name, raw) in cases {
        assert_equivalent(raw, name);
    }
}

#[test]
fn phase8c2_matches_generated_valid_corpus() {
    for seed in 0..512 {
        let raw = generated_valid_csv(seed);
        assert_equivalent(&raw, &format!("generated_valid_{seed}"));
    }
}

#[test]
fn phase8c2_matches_exhaustive_small_ascii_corpus() {
    const ALPHABET: [u8; 5] = [b'a', b',', b'"', b'\r', b'\n'];

    let mut checked = 0_usize;
    for length in 0_u32..=6 {
        let total = ALPHABET.len().pow(length);
        for number in 0..total {
            let mut value = number;
            let mut raw = vec![0_u8; length as usize];
            for byte in &mut raw {
                *byte = ALPHABET[value % ALPHABET.len()];
                value /= ALPHABET.len();
            }

            assert_equivalent(&raw, &format!("exhaustive_len_{length}_case_{number}"));
            checked += 1;
        }
    }

    assert_eq!(checked, 19_531);
}

#[test]
fn phase8c2_matches_invalid_utf8_positions() {
    let templates: &[&[u8]] = &[
        b"a,b\n1,2\n",
        b"a,b\r\n1,\"x,y\"\r\n",
        b"a,b\r1,\"x\ry\"\r",
        b"a,b\n1,\"x\ny\"\n",
    ];

    let mut checked = 0_usize;
    for (template_index, template) in templates.iter().enumerate() {
        for position in 0..=template.len() {
            let mut raw = template.to_vec();
            raw.insert(position, 0xff);
            assert_equivalent(
                &raw,
                &format!("invalid_utf8_template_{template_index}_position_{position}"),
            );
            checked += 1;
        }
    }

    assert!(checked >= 40);
}
