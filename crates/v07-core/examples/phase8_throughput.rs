use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;
use v07_core::{load_csv, restore_python_archive, split_csv_records};

const MIB: f64 = 1024.0 * 1024.0;

const ARCHIVE: &[u8] = include_bytes!("../tests/fixtures/python_v07_none_v1.v07t.bin");
const EXPECTED_CSV: &[u8] = include_bytes!("../tests/fixtures/python_v07_expected.csv.bin");

#[derive(Debug)]
struct Config {
    output: PathBuf,
    profile: String,
    target_mib: u64,
    samples: usize,
    git_sha: String,
}

fn parse_args() -> Result<Config, String> {
    let mut output = PathBuf::from("phase8-throughput-result.json");
    let mut profile = String::from("local-development");
    let mut target_mib = 4_u64;
    let mut samples = 5_usize;
    let mut git_sha = env::var("GITHUB_SHA").unwrap_or_else(|_| String::from("unknown"));

    let mut args = env::args().skip(1);
    while let Some(argument) = args.next() {
        let value = match argument.as_str() {
            "--output" | "--profile" | "--target-mib" | "--samples" | "--git-sha" => args
                .next()
                .ok_or_else(|| format!("missing value for {argument}"))?,
            "--help" | "-h" => {
                println!(
                    "phase8_throughput --output PATH --profile NAME \
                     --target-mib N --samples N --git-sha SHA"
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
            _ => unreachable!("known argument"),
        }
    }

    if target_mib == 0 {
        return Err(String::from("--target-mib must be positive"));
    }
    if samples < 3 {
        return Err(String::from("--samples must be at least 3"));
    }

    Ok(Config {
        output,
        profile,
        target_mib,
        samples,
        git_sha,
    })
}

fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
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

fn classify_result(profile: &str) -> &'static str {
    if profile.starts_with("self-hosted") {
        "SELF_HOSTED_REFERENCE_CANDIDATE"
    } else if env::var("GITHUB_ACTIONS").as_deref() == Ok("true") {
        "GITHUB_HOSTED_REGRESSION_ONLY"
    } else {
        "LOCAL_DEVELOPMENT_ONLY"
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = parse_args()
        .map_err(|message| std::io::Error::new(std::io::ErrorKind::InvalidInput, message))?;

    let restored = restore_python_archive(ARCHIVE).expect("Python V07 archive must restore");
    assert_eq!(restored.raw, EXPECTED_CSV);
    assert_eq!(restored.raw.len(), 380);
    assert_eq!(restored.trace_count, 3);
    split_csv_records(EXPECTED_CSV).expect("restored CSV records must split");
    load_csv(EXPECTED_CSV).expect("restored CSV must load");

    let mut cases = Vec::new();

    cases.push(measure(
        "csv_record_split",
        "csv_record_split",
        "csv_input_bytes",
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        config.target_mib,
        config.samples,
        || {
            let records =
                split_csv_records(black_box(EXPECTED_CSV)).expect("validated CSV must split");
            let length = records.len();
            black_box(records);
            length
        },
    ));

    cases.push(measure(
        "csv_load",
        "csv_load",
        "csv_input_bytes",
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        config.target_mib,
        config.samples,
        || {
            let loaded = load_csv(black_box(EXPECTED_CSV)).expect("validated CSV must load");
            black_box(loaded);
            1
        },
    ));

    cases.push(measure(
        "archive_restore",
        "archive_restore_with_sidecar",
        "restored_output_bytes",
        ARCHIVE.len(),
        EXPECTED_CSV.len(),
        EXPECTED_CSV.len(),
        config.target_mib,
        config.samples,
        || {
            let restored =
                restore_python_archive(black_box(ARCHIVE)).expect("validated archive must restore");
            let length = restored.raw.len();
            black_box(restored);
            length
        },
    ));

    cases.push(measure(
        "restored_csv_sha256",
        "sha256",
        "hashed_input_bytes",
        EXPECTED_CSV.len(),
        64,
        EXPECTED_CSV.len(),
        config.target_mib,
        config.samples,
        || {
            let digest = sha256_hex(black_box(EXPECTED_CSV));
            let length = digest.len();
            black_box(digest);
            length
        },
    ));

    let result = json!({
        "schema": "PHASE8_RUST_NATIVE_THROUGHPUT_RESULT_V1",
        "status": "PASS",
        "engine": "v07",
        "profile": config.profile.clone(),
        "result_class": classify_result(&config.profile),
        "method": "REPEATED_COMPATIBILITY_FIXTURE_REPLAY",
        "git_sha": config.git_sha.clone(),
        "target_mib_per_case": config.target_mib,
        "sample_count": config.samples,
        "runner": {
            "os": env::consts::OS,
            "arch": env::consts::ARCH,
            "runner_name": env::var("RUNNER_NAME").ok(),
            "runner_os": env::var("RUNNER_OS").ok(),
            "runner_arch": env::var("RUNNER_ARCH").ok(),
            "runner_environment": env::var("RUNNER_ENVIRONMENT").ok(),
            "github_run_id": env::var("GITHUB_RUN_ID").ok(),
            "github_run_attempt": env::var("GITHUB_RUN_ATTEMPT").ok(),
        },
        "fixtures": [
            {
                "name": "python_v07_none_v1",
                "archive_bytes": ARCHIVE.len(),
                "restored_bytes": EXPECTED_CSV.len(),
                "trace_count": 3,
                "archive_sha256": sha256_hex(ARCHIVE),
                "restored_sha256": sha256_hex(EXPECTED_CSV),
            }
        ],
        "coverage": {
            "implemented": [
                "csv_record_split",
                "csv_load",
                "archive_restore",
                "normal_form_sidecar_decode_inside_archive_restore",
                "csv_reconstruction_inside_archive_restore",
                "sha256"
            ],
            "deferred": [
                "isolated_sidecar_decode",
                "dependency_graph",
                "canonicalization",
                "fingerprint",
                "filesystem_read",
                "filesystem_write",
                "native_archive_encoder"
            ],
            "deferred_reason": "The Phase 8A evidence exposes stable archive and CSV entry points but not a benchmark adapter that isolates graph and canonicalization setup without duplicating production logic."
        },
        "claims": {
            "official_production_throughput": false,
            "large_single_archive_scaling": false,
            "github_hosted_values_are_regression_only": true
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
    println!("RESULT_CLASS={}", classify_result(&config.profile));
    println!(
        "CASE_COUNT={}",
        result["cases"].as_array().map_or(0, Vec::len)
    );
    println!("OUTPUT={}", config.output.display());
    println!("FINAL_MARKER=PASS_V07_PHASE8_RUST_NATIVE_THROUGHPUT_V01");
    Ok(())
}
