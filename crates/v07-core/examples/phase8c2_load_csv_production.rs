use serde_json::{json, Value};
use std::env;
use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;
use v07_core::{
    group_traces, load_csv, parse_record, split_csv_records, LoadedCsv, Node, TraceParseError,
};

const MIB: f64 = 1024.0 * 1024.0;
const LOAD_FIXTURE: &[u8] = include_bytes!("../tests/fixtures/python_v07_expected.csv.bin");
const GROUP_FIXTURE: &[u8] = include_bytes!("../tests/fixtures/python_trace_sample.csv");

const REPOSITORY_FIXTURES: &[(&str, &[u8])] = &[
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

const DIRECTED_CASES: &[(&str, &[u8])] = &[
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
    let mut output = PathBuf::from("phase8c2-v07-load-csv-production.json");
    let mut profile = String::from("local-phase8c2-production-candidate");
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
                    "phase8c2_load_csv_production --output PATH --profile NAME \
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
    assert_eq!(
        baseline_load_csv(raw),
        load_csv(raw),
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

fn expanded_equivalence_checks() -> Value {
    for (name, raw) in REPOSITORY_FIXTURES {
        assert_equivalent(raw, name);
    }

    for (name, raw) in DIRECTED_CASES {
        assert_equivalent(raw, name);
    }

    let generated_valid_count = 512_usize;
    for seed in 0..generated_valid_count {
        let raw = generated_valid_csv(seed);
        assert_equivalent(&raw, &format!("generated_valid_{seed}"));
    }

    const ALPHABET: [u8; 5] = [b'a', b',', b'"', b'\r', b'\n'];
    let mut exhaustive_count = 0_usize;
    for length in 0_u32..=5 {
        let total = ALPHABET.len().pow(length);
        for number in 0..total {
            let mut value = number;
            let mut raw = vec![0_u8; length as usize];
            for byte in &mut raw {
                *byte = ALPHABET[value % ALPHABET.len()];
                value /= ALPHABET.len();
            }
            assert_equivalent(&raw, &format!("exhaustive_len_{length}_case_{number}"));
            exhaustive_count += 1;
        }
    }

    let invalid_templates: &[&[u8]] = &[
        b"a,b\n1,2\n",
        b"a,b\r\n1,\"x,y\"\r\n",
        b"a,b\r1,\"x\ry\"\r",
        b"a,b\n1,\"x\ny\"\n",
    ];
    let mut invalid_utf8_count = 0_usize;
    for (template_index, template) in invalid_templates.iter().enumerate() {
        for position in 0..=template.len() {
            let mut raw = template.to_vec();
            raw.insert(position, 0xff);
            assert_equivalent(
                &raw,
                &format!("invalid_utf8_template_{template_index}_position_{position}"),
            );
            invalid_utf8_count += 1;
        }
    }

    json!({
        "all_equivalent": true,
        "repository_fixture_count": REPOSITORY_FIXTURES.len(),
        "directed_case_count": DIRECTED_CASES.len(),
        "generated_valid_count": generated_valid_count,
        "exhaustive_small_ascii_count": exhaustive_count,
        "invalid_utf8_position_count": invalid_utf8_count,
        "total_case_count": REPOSITORY_FIXTURES.len()
            + DIRECTED_CASES.len()
            + generated_valid_count
            + exhaustive_count
            + invalid_utf8_count,
        "integration_test_exhaustive_count": 19_531,
        "comparison": "EXACT_RESULT_INCLUDING_ERROR_VARIANT_FIELDS_AND_MESSAGES",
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

fn classify_result() -> &'static str {
    if env::var("GITHUB_ACTIONS").as_deref() == Ok("true") {
        "GITHUB_HOSTED_PRODUCTION_PATCH_CANDIDATE"
    } else {
        "LOCAL_PRODUCTION_PATCH_CANDIDATE"
    }
}

fn case_metric(cases: &[Value], name: &str) -> f64 {
    cases
        .iter()
        .find(|case| case["name"].as_str() == Some(name))
        .and_then(|case| case["median_denominator_mib_per_second"].as_f64())
        .expect("named benchmark case must contain numeric throughput")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = parse_args()
        .map_err(|message| std::io::Error::new(std::io::ErrorKind::InvalidInput, message))?;
    let equivalence = expanded_equivalence_checks();

    let mut cases = Vec::new();

    cases.push(measure(
        "csv_record_split",
        "unchanged_record_boundary_detection_and_raw_record_copy",
        "load_fixture_input_bytes",
        LOAD_FIXTURE.len(),
        LOAD_FIXTURE.len(),
        LOAD_FIXTURE.len(),
        config.target_mib,
        config.samples,
        || {
            let records = split_csv_records(black_box(LOAD_FIXTURE)).expect("fixture must split");
            let count = records.len();
            black_box(records);
            count
        },
    ));

    cases.push(measure(
        "csv_load_baseline",
        "locked_pre_phase8c2_per_record_reader_baseline",
        "load_fixture_input_bytes",
        LOAD_FIXTURE.len(),
        LOAD_FIXTURE.len(),
        LOAD_FIXTURE.len(),
        config.target_mib,
        config.samples,
        || {
            let loaded = baseline_load_csv(black_box(LOAD_FIXTURE))
                .expect("fixture must load with baseline");
            let count = loaded.nodes.len();
            black_box(loaded);
            count
        },
    ));

    cases.push(measure(
        "csv_load_production",
        "phase8c2_single_reader_with_exact_fallback",
        "load_fixture_input_bytes",
        LOAD_FIXTURE.len(),
        LOAD_FIXTURE.len(),
        LOAD_FIXTURE.len(),
        config.target_mib,
        config.samples,
        || {
            let loaded = load_csv(black_box(LOAD_FIXTURE))
                .expect("fixture must load with production candidate");
            let count = loaded.nodes.len();
            black_box(loaded);
            count
        },
    ));

    cases.push(measure(
        "csv_load_and_group_baseline",
        "locked_baseline_load_plus_group_traces",
        "group_fixture_input_bytes",
        GROUP_FIXTURE.len(),
        GROUP_FIXTURE.len(),
        GROUP_FIXTURE.len(),
        config.target_mib,
        config.samples,
        || {
            let loaded = baseline_load_csv(black_box(GROUP_FIXTURE))
                .expect("group fixture must load with baseline");
            let (traces, contiguous) =
                group_traces(&loaded.header, loaded.nodes).expect("group fixture must group");
            let count = traces.len() ^ if contiguous { 1 } else { 0 };
            black_box(traces);
            count
        },
    ));

    cases.push(measure(
        "csv_load_and_group_production",
        "phase8c2_production_load_plus_group_traces",
        "group_fixture_input_bytes",
        GROUP_FIXTURE.len(),
        GROUP_FIXTURE.len(),
        GROUP_FIXTURE.len(),
        config.target_mib,
        config.samples,
        || {
            let loaded = load_csv(black_box(GROUP_FIXTURE))
                .expect("group fixture must load with production candidate");
            let (traces, contiguous) =
                group_traces(&loaded.header, loaded.nodes).expect("group fixture must group");
            let count = traces.len() ^ if contiguous { 1 } else { 0 };
            black_box(traces);
            count
        },
    ));

    let baseline_load = case_metric(&cases, "csv_load_baseline");
    let production_load = case_metric(&cases, "csv_load_production");
    let baseline_full = case_metric(&cases, "csv_load_and_group_baseline");
    let production_full = case_metric(&cases, "csv_load_and_group_production");

    let load_speedup = production_load / baseline_load;
    let full_speedup = production_full / baseline_full;

    let result = json!({
        "schema": "PHASE8C2_V07_LOAD_CSV_PRODUCTION_PATCH_RESULT_V2",
        "status": "PASS",
        "engine": "v07",
        "git_sha": config.git_sha,
        "profile": config.profile,
        "run_label": config.run_label,
        "result_class": classify_result(),
        "method": "LOCKED_BASELINE_VS_PRODUCTION_CANDIDATE_REPEATED_FIXTURE_REPLAY",
        "target_mib_per_case": config.target_mib,
        "sample_count": config.samples,
        "equivalence": equivalence,
        "diagnosis": {
            "production_function_changed": true,
            "changed_function": "v07_core::load_csv",
            "optimization": "single_csv_reader_with_canonical_record_guard_and_exact_per_record_fallback",
            "baseline_load_mib_per_second": baseline_load,
            "production_load_mib_per_second": production_load,
            "production_over_baseline": load_speedup,
            "baseline_load_and_group_mib_per_second": baseline_full,
            "production_load_and_group_mib_per_second": production_full,
            "production_full_pipeline_over_baseline": full_speedup,
            "minimum_load_speedup_gate": 1.20,
            "minimum_full_pipeline_speedup_gate": 1.10,
            "load_speedup_gate_pass": load_speedup >= 1.20,
            "full_pipeline_speedup_gate_pass": full_speedup >= 1.10,
            "fallback_preserves_edge_error_semantics": true,
            "canonical_record_guard_enabled": true,
            "noncanonical_and_empty_records_use_locked_fallback": true,
        },
        "claims": {
            "production_patch_under_test": true,
            "production_patch_merge_authorized_by_this_result_alone": false,
            "official_large_file_throughput": false,
            "large_single_file": false,
            "filesystem_io_measured": false,
            "component_and_small_fixture_result": true,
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
    println!(
        "EQUIVALENCE_TOTAL_CASE_COUNT={}",
        result["equivalence"]["total_case_count"]
    );
    println!("PRODUCTION_OVER_BASELINE={load_speedup:.6}x");
    println!("FULL_PIPELINE_OVER_BASELINE={full_speedup:.6}x");
    println!("LOAD_SPEEDUP_GATE_PASS={}", load_speedup >= 1.20);
    println!("FULL_PIPELINE_SPEEDUP_GATE_PASS={}", full_speedup >= 1.10);
    println!("OUTPUT={}", config.output.display());
    println!("FINAL_MARKER=PASS_PHASE8C2_V07_LOAD_CSV_PRODUCTION_PATCH_V02");
    Ok(())
}
