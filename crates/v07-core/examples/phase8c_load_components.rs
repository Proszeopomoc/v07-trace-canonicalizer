use serde_json::{json, Value};
use std::env;
use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;
use v07_core::{
    load_csv, parse_record, split_csv_records, LoadedCsv, Node, RawRecord, TraceParseError,
};

const MIB: f64 = 1024.0 * 1024.0;
const EXPECTED_CSV: &[u8] = include_bytes!("../tests/fixtures/python_v07_expected.csv.bin");

const ACCEPTED_FIXTURES: &[(&str, &[u8])] = &[
    (
        "python_v07_expected",
        include_bytes!("../tests/fixtures/python_v07_expected.csv.bin"),
    ),
    (
        "python_canonical_cases",
        include_bytes!("../tests/fixtures/python_canonical_cases.csv"),
    ),
    (
        "python_dependency_cases",
        include_bytes!("../tests/fixtures/python_dependency_cases.csv"),
    ),
    (
        "python_strict_resource_cases",
        include_bytes!("../tests/fixtures/python_strict_resource_cases.csv"),
    ),
    (
        "python_trace_sample",
        include_bytes!("../tests/fixtures/python_trace_sample.csv"),
    ),
];

const MALFORMED_FIXTURES: &[(&str, &[u8])] = &[
    ("needs_data", b"a,b\r\n"),
    ("field_count", b"a,b\r\n1\r\n"),
    ("unterminated_quote", b"a,b\r\n\"unterminated\r\n"),
    ("invalid_utf8", b"\xff,b\r\n1,2\r\n"),
];

#[derive(Debug)]
struct Config {
    output: PathBuf,
    profile: String,
    target_mib: u64,
    samples: usize,
    git_sha: String,
    run_label: String,
}

fn parse_args() -> Result<Config, String> {
    let mut output = PathBuf::from("phase8c1-v07-load-components.json");
    let mut profile = String::from("local-phase8c1-diagnostic");
    let mut target_mib = 4_u64;
    let mut samples = 7_usize;
    let mut git_sha = env::var("GITHUB_SHA").unwrap_or_else(|_| String::from("unknown"));
    let mut run_label = String::from("run-1");

    let mut args = env::args().skip(1);
    while let Some(argument) = args.next() {
        let value = match argument.as_str() {
            "--output" | "--profile" | "--target-mib" | "--samples" | "--git-sha"
            | "--run-label" => args
                .next()
                .ok_or_else(|| format!("missing value for {argument}"))?,
            "--help" | "-h" => {
                println!(
                    "phase8c_load_components --output PATH --profile NAME \
                     --target-mib N --samples N --git-sha SHA --run-label LABEL"
                );
                std::process::exit(0);
            }
            _ => return Err(format!("unknown argument: {argument}")),
        };

        match argument.as_str() {
            "--output" => output = PathBuf::from(value),
            "--profile" => profile = value,
            "--target-mib" => {
                target_mib = value
                    .parse::<u64>()
                    .map_err(|error| format!("invalid --target-mib: {error}"))?;
            }
            "--samples" => {
                samples = value
                    .parse::<usize>()
                    .map_err(|error| format!("invalid --samples: {error}"))?;
            }
            "--git-sha" => git_sha = value,
            "--run-label" => run_label = value,
            _ => unreachable!("known argument"),
        }
    }

    if target_mib == 0 {
        return Err(String::from("--target-mib must be positive"));
    }
    if samples < 5 {
        return Err(String::from("--samples must be at least 5"));
    }

    Ok(Config {
        output,
        profile,
        target_mib,
        samples,
        git_sha,
        run_label,
    })
}

fn median(values: &[f64]) -> f64 {
    let mut ordered = values.to_vec();
    ordered.sort_by(f64::total_cmp);
    let middle = ordered.len() / 2;
    if ordered.len() % 2 == 0 {
        (ordered[middle - 1] + ordered[middle]) / 2.0
    } else {
        ordered[middle]
    }
}

fn operations_for_target(target_mib: u64, denominator_bytes: usize) -> usize {
    let target_bytes = (target_mib as u128) * 1024_u128 * 1024_u128;
    let denominator = denominator_bytes.max(1) as u128;
    let operations = target_bytes.div_ceil(denominator);
    usize::try_from(operations).unwrap_or(usize::MAX)
}

#[allow(clippy::too_many_arguments)]
fn measure<F>(
    name: &str,
    operation_class: &str,
    denominator: &str,
    input_bytes_per_operation: usize,
    output_bytes_per_operation: usize,
    denominator_bytes_per_operation: usize,
    target_mib: u64,
    samples: usize,
    mut operation: F,
) -> Value
where
    F: FnMut() -> usize,
{
    let operations_per_sample = operations_for_target(target_mib, denominator_bytes_per_operation);
    let warmup_operations = operations_per_sample.clamp(16, 4096);

    let mut warmup_sink = 0_usize;
    for _ in 0..warmup_operations {
        warmup_sink ^= black_box(operation());
    }
    black_box(warmup_sink);

    let mut sample_seconds = Vec::with_capacity(samples);
    let mut sample_sinks = Vec::with_capacity(samples);

    for _ in 0..samples {
        let started = Instant::now();
        let mut sink = 0_usize;
        for _ in 0..operations_per_sample {
            sink ^= black_box(operation());
        }
        let elapsed = started.elapsed().as_secs_f64();
        black_box(sink);
        sample_seconds.push(elapsed);
        sample_sinks.push(sink);
    }

    let median_seconds = median(&sample_seconds);
    let operations_per_second = operations_per_sample as f64 / median_seconds;
    let input_mib_per_second = operations_per_second * input_bytes_per_operation as f64 / MIB;
    let output_mib_per_second = operations_per_second * output_bytes_per_operation as f64 / MIB;
    let denominator_mib_per_second =
        operations_per_second * denominator_bytes_per_operation as f64 / MIB;

    json!({
        "name": name,
        "operation_class": operation_class,
        "denominator": denominator,
        "input_bytes_per_operation": input_bytes_per_operation,
        "output_bytes_per_operation": output_bytes_per_operation,
        "denominator_bytes_per_operation": denominator_bytes_per_operation,
        "operations_per_sample": operations_per_sample,
        "warmup_operations": warmup_operations,
        "sample_count": samples,
        "sample_seconds": sample_seconds,
        "sample_sinks": sample_sinks,
        "median_wall_seconds": median_seconds,
        "median_operations_per_second": operations_per_second,
        "median_input_mib_per_second": input_mib_per_second,
        "median_output_mib_per_second": output_mib_per_second,
        "median_denominator_mib_per_second": denominator_mib_per_second,
    })
}

fn validate_record_utf8(records: &[RawRecord]) -> Result<(), TraceParseError> {
    for record in records {
        std::str::from_utf8(&record.body)
            .map_err(|error| TraceParseError::InvalidUtf8(error.to_string()))?;
    }
    Ok(())
}

fn parse_all_rows_single_reader(
    raw: &[u8],
    records: &[RawRecord],
) -> Result<Vec<Vec<String>>, TraceParseError> {
    validate_record_utf8(records)?;

    // The production path parses each raw record independently and performs
    // its own field-count check in load_csv. A whole-file reader with
    // flexible(false) reports csv::Error::UnequalLengths before that manual
    // check, changing TraceParseError::FieldCount into TraceParseError::Csv.
    //
    // Keep the benchmark candidate semantically aligned with load_csv:
    // parse all logical rows with one reader, allow varying row widths here,
    // and let validate_shape/load_csv_single_reader_candidate produce the
    // canonical FieldCount error with the same row/actual/expected values.
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(raw);

    let rows = reader
        .records()
        .map(|row| {
            row.map(|record| record.iter().map(ToOwned::to_owned).collect::<Vec<_>>())
                .map_err(|error| TraceParseError::Csv(error.to_string()))
        })
        .collect::<Result<Vec<_>, _>>()?;

    if rows.len() != records.len() {
        return Err(TraceParseError::LogicalRowCount(rows.len()));
    }

    Ok(rows)
}

fn validate_shape(header_len: usize, rows: &[Vec<String>]) -> Result<usize, TraceParseError> {
    for (index, fields) in rows.iter().enumerate() {
        if fields.len() != header_len {
            return Err(TraceParseError::FieldCount {
                row: index + 2,
                actual: fields.len(),
                expected: header_len,
            });
        }
    }
    Ok(rows.iter().map(Vec::len).sum())
}

fn load_csv_single_reader_candidate(raw: &[u8]) -> Result<LoadedCsv, TraceParseError> {
    let records = split_csv_records(raw)?;

    if records.len() < 2 {
        return Err(TraceParseError::NeedsHeaderAndData);
    }

    let header_raw = records[0].raw();
    let parsed_rows = parse_all_rows_single_reader(raw, &records)?;
    let mut parsed_iter = parsed_rows.into_iter();
    let header = parsed_iter
        .next()
        .expect("record count was checked before parsing");
    let mut nodes = Vec::with_capacity(records.len() - 1);

    for (index, (record, fields)) in records.into_iter().skip(1).zip(parsed_iter).enumerate() {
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

fn equivalence_checks() -> Value {
    let mut accepted = Vec::new();
    for (name, raw) in ACCEPTED_FIXTURES {
        let current = load_csv(raw);
        let candidate = load_csv_single_reader_candidate(raw);
        assert_eq!(
            current, candidate,
            "candidate changed accepted fixture behavior: {name}"
        );
        accepted.push(json!({
            "name": name,
            "bytes": raw.len(),
            "equivalent": true,
        }));
    }

    let mut malformed = Vec::new();
    for (name, raw) in MALFORMED_FIXTURES {
        let current = load_csv(raw);
        let candidate = load_csv_single_reader_candidate(raw);
        assert_eq!(
            current, candidate,
            "candidate changed malformed fixture behavior: {name}"
        );
        malformed.push(json!({
            "name": name,
            "bytes": raw.len(),
            "equivalent": true,
            "error": current.err().map(|error| error.to_string()),
        }));
    }

    json!({
        "accepted_fixture_count": accepted.len(),
        "malformed_fixture_count": malformed.len(),
        "all_equivalent": true,
        "accepted": accepted,
        "malformed": malformed,
    })
}

fn classify_result() -> &'static str {
    if env::var("GITHUB_ACTIONS").as_deref() == Ok("true") {
        "GITHUB_HOSTED_COMPONENT_DIAGNOSTIC_ONLY"
    } else {
        "LOCAL_COMPONENT_DIAGNOSTIC_ONLY"
    }
}

fn case_metric(cases: &[Value], name: &str) -> f64 {
    cases
        .iter()
        .find(|case| case["name"].as_str() == Some(name))
        .and_then(|case| case["median_denominator_mib_per_second"].as_f64())
        .expect("named benchmark case must contain a numeric throughput")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = parse_args()
        .map_err(|message| std::io::Error::new(std::io::ErrorKind::InvalidInput, message))?;

    assert_eq!(EXPECTED_CSV.len(), 380);
    let equivalence = equivalence_checks();

    let records_template = split_csv_records(EXPECTED_CSV)?;
    let parsed_per_record_template = records_template
        .iter()
        .map(parse_record)
        .collect::<Result<Vec<_>, _>>()?;
    let single_reader_template = parse_all_rows_single_reader(EXPECTED_CSV, &records_template)?;

    assert_eq!(parsed_per_record_template, single_reader_template);
    let header_len = parsed_per_record_template[0].len();
    validate_shape(header_len, &parsed_per_record_template[1..])?;

    let mut cases = Vec::new();

    cases.push(measure(
        "csv_record_split",
        "record_boundary_detection_and_raw_record_copy",
        "csv_input_bytes",
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        config.target_mib,
        config.samples,
        || {
            let records =
                split_csv_records(black_box(EXPECTED_CSV)).expect("validated CSV must split");
            let count = records.len();
            black_box(records);
            count
        },
    ));

    cases.push(measure(
        "csv_parse_per_record",
        "current_parser_construction_and_field_materialization",
        "csv_input_bytes",
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        config.target_mib,
        config.samples,
        || {
            let mut field_count = 0_usize;
            for record in black_box(&records_template) {
                let fields = parse_record(record).expect("validated record must parse");
                field_count += fields.len();
                black_box(fields);
            }
            field_count
        },
    ));

    cases.push(measure(
        "csv_parse_single_reader",
        "single_parser_field_materialization_candidate",
        "csv_input_bytes",
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        config.target_mib,
        config.samples,
        || {
            let rows = parse_all_rows_single_reader(black_box(EXPECTED_CSV), &records_template)
                .expect("validated CSV must parse");
            let field_count = rows.iter().map(Vec::len).sum();
            black_box(rows);
            field_count
        },
    ));

    cases.push(measure(
        "csv_shape_validation_only",
        "field_count_validation_without_parsing_or_allocation",
        "csv_input_bytes",
        EXPECTED_CSV.len(),
        0,
        EXPECTED_CSV.len(),
        config.target_mib,
        config.samples,
        || {
            validate_shape(
                black_box(header_len),
                black_box(&parsed_per_record_template[1..]),
            )
            .expect("validated rows must match header")
        },
    ));

    cases.push(measure(
        "csv_load_current",
        "production_load_csv",
        "csv_input_bytes",
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        config.target_mib,
        config.samples,
        || {
            let loaded = load_csv(black_box(EXPECTED_CSV)).expect("validated CSV must load");
            let count = loaded.nodes.len();
            black_box(loaded);
            count
        },
    ));

    cases.push(measure(
        "csv_load_single_reader_candidate",
        "benchmark_only_candidate_no_production_change",
        "csv_input_bytes",
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        config.target_mib,
        config.samples,
        || {
            let loaded = load_csv_single_reader_candidate(black_box(EXPECTED_CSV))
                .expect("validated CSV must load");
            let count = loaded.nodes.len();
            black_box(loaded);
            count
        },
    ));

    let current_mib = case_metric(&cases, "csv_load_current");
    let candidate_mib = case_metric(&cases, "csv_load_single_reader_candidate");
    let parse_current_mib = case_metric(&cases, "csv_parse_per_record");
    let parse_candidate_mib = case_metric(&cases, "csv_parse_single_reader");

    let result = json!({
        "schema": "PHASE8C1_V07_LOAD_COMPONENT_BENCHMARK_RESULT_V1",
        "status": "PASS",
        "engine": "v07",
        "git_sha": config.git_sha,
        "profile": config.profile,
        "run_label": config.run_label,
        "result_class": classify_result(),
        "method": "REPEATED_COMPATIBILITY_FIXTURE_REPLAY_COMPONENT_DIAGNOSTIC",
        "target_mib_per_case": config.target_mib,
        "sample_count": config.samples,
        "fixture": {
            "name": "python_v07_expected.csv.bin",
            "bytes": EXPECTED_CSV.len(),
            "record_count": records_template.len(),
            "data_row_count": records_template.len() - 1,
            "header_field_count": header_len,
        },
        "equivalence": equivalence,
        "diagnosis": {
            "production_function_changed": false,
            "candidate_location": "benchmark_example_only",
            "current_load_mib_per_second": current_mib,
            "candidate_load_mib_per_second": candidate_mib,
            "candidate_over_current": candidate_mib / current_mib,
            "per_record_parse_mib_per_second": parse_current_mib,
            "single_reader_parse_mib_per_second": parse_candidate_mib,
            "single_reader_parse_over_per_record": parse_candidate_mib / parse_current_mib,
            "bufreader_hypothesis_tested": false,
            "filesystem_io_in_benchmark": false,
            "single_reader_flexible_field_count_mode": true,
            "field_count_validation_location": "manual_candidate_check_matching_load_csv",
            "error_equivalence_scope": "LOCKED_5_ACCEPTED_PLUS_4_MALFORMED_FIXTURES",
        },
        "claims": {
            "production_optimization": false,
            "official_production_throughput": false,
            "large_single_file": false,
            "component_results_are_diagnostic_only": true,
            "performance_threshold_required_for_benchmark_merge": false,
        },
        "runner": {
            "os": env::consts::OS,
            "arch": env::consts::ARCH,
            "runner_name": env::var("RUNNER_NAME").ok(),
            "runner_os": env::var("RUNNER_OS").ok(),
            "runner_arch": env::var("RUNNER_ARCH").ok(),
            "github_run_id": env::var("GITHUB_RUN_ID").ok(),
            "github_run_attempt": env::var("GITHUB_RUN_ATTEMPT").ok(),
        },
        "cases": cases,
    });

    if let Some(parent) = config.output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(&config.output, serde_json::to_vec_pretty(&result)?)?;

    println!("STATUS=PASS");
    println!("ENGINE=v07");
    println!("RESULT_CLASS={}", classify_result());
    println!("CASE_COUNT=6");
    println!("EQUIVALENCE_ACCEPTED_FIXTURES=5");
    println!("EQUIVALENCE_MALFORMED_FIXTURES=4");
    println!("CANDIDATE_OVER_CURRENT={:.6}x", candidate_mib / current_mib);
    println!(
        "SINGLE_READER_PARSE_OVER_PER_RECORD={:.6}x",
        parse_candidate_mib / parse_current_mib
    );
    println!("PRODUCTION_CODE_CHANGED=False");
    println!("OUTPUT={}", config.output.display());
    println!("FINAL_MARKER=PASS_PHASE8C1_V07_LOAD_COMPONENT_BENCHMARK_V01");
    Ok(())
}
