#!/usr/bin/env python3
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import Any

EXPECTED_CASES = [
    "csv_record_split",
    "csv_parse_per_record",
    "csv_parse_single_reader",
    "csv_shape_validation_only",
    "csv_load_current",
    "csv_load_single_reader_candidate",
]


def fail(message: str) -> None:
    raise SystemExit(f"VALIDATION_FAIL={message}")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest().upper()


def require(condition: bool, message: str) -> None:
    if not condition:
        fail(message)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--result", required=True, type=Path)
    parser.add_argument("--receipt", required=True, type=Path)
    parser.add_argument("--expected-sha", required=True)
    parser.add_argument("--expected-class", required=True)
    parser.add_argument("--expected-samples", required=True, type=int)
    parser.add_argument("--expected-target-mib", required=True, type=int)
    args = parser.parse_args()

    require(args.result.is_file(), f"RESULT_NOT_FOUND PATH={args.result}")
    data: dict[str, Any] = json.loads(args.result.read_text(encoding="utf-8"))

    require(data.get("schema") == "PHASE8C1_V07_LOAD_COMPONENT_BENCHMARK_RESULT_V1", "SCHEMA")
    require(data.get("status") == "PASS", "STATUS")
    require(data.get("engine") == "v07", "ENGINE")
    require(data.get("git_sha") == args.expected_sha, "GIT_SHA")
    require(data.get("result_class") == args.expected_class, "RESULT_CLASS")
    require(data.get("sample_count") == args.expected_samples, "SAMPLE_COUNT")
    require(data.get("target_mib_per_case") == args.expected_target_mib, "TARGET_MIB")

    equivalence = data.get("equivalence", {})
    require(equivalence.get("all_equivalent") is True, "EQUIVALENCE")
    require(equivalence.get("accepted_fixture_count") == 5, "ACCEPTED_FIXTURE_COUNT")
    require(equivalence.get("malformed_fixture_count") == 4, "MALFORMED_FIXTURE_COUNT")

    claims = data.get("claims", {})
    require(claims.get("production_optimization") is False, "PRODUCTION_OPTIMIZATION_CLAIM")
    require(claims.get("official_production_throughput") is False, "PRODUCTION_CLAIM")
    require(claims.get("large_single_file") is False, "LARGE_FILE_CLAIM")
    require(claims.get("component_results_are_diagnostic_only") is True, "DIAGNOSTIC_CLASS")

    diagnosis = data.get("diagnosis", {})
    require(diagnosis.get("production_function_changed") is False, "PRODUCTION_FUNCTION_CHANGED")
    require(diagnosis.get("candidate_location") == "benchmark_example_only", "CANDIDATE_LOCATION")
    require(diagnosis.get("filesystem_io_in_benchmark") is False, "FILESYSTEM_IO")
    require(diagnosis.get("bufreader_hypothesis_tested") is False, "BUFREADER_CLAIM")
    require(
        diagnosis.get("single_reader_flexible_field_count_mode") is True,
        "SINGLE_READER_FIELD_COUNT_MODE",
    )
    require(
        diagnosis.get("field_count_validation_location")
        == "manual_candidate_check_matching_load_csv",
        "FIELD_COUNT_VALIDATION_LOCATION",
    )
    require(
        diagnosis.get("error_equivalence_scope")
        == "LOCKED_5_ACCEPTED_PLUS_4_MALFORMED_FIXTURES",
        "ERROR_EQUIVALENCE_SCOPE",
    )

    cases = data.get("cases")
    require(isinstance(cases, list), "CASES_NOT_LIST")
    names = [case.get("name") for case in cases]
    require(names == EXPECTED_CASES, f"CASE_NAMES ACTUAL={names}")

    for case in cases:
        require(case.get("sample_count") == args.expected_samples, f"CASE_SAMPLES {case.get('name')}")
        samples = case.get("sample_seconds")
        require(isinstance(samples, list) and len(samples) == args.expected_samples, f"CASE_SAMPLE_LIST {case.get('name')}")
        require(all(isinstance(value, (int, float)) and value > 0 for value in samples), f"CASE_SAMPLE_VALUES {case.get('name')}")
        throughput = case.get("median_denominator_mib_per_second")
        require(isinstance(throughput, (int, float)) and throughput > 0, f"CASE_THROUGHPUT {case.get('name')}")

    current = float(diagnosis["current_load_mib_per_second"])
    candidate = float(diagnosis["candidate_load_mib_per_second"])
    parse_current = float(diagnosis["per_record_parse_mib_per_second"])
    parse_candidate = float(diagnosis["single_reader_parse_mib_per_second"])
    require(current > 0 and candidate > 0 and parse_current > 0 and parse_candidate > 0, "DIAGNOSIS_METRICS")

    receipt = {
        "schema": "PHASE8C1_V07_LOAD_COMPONENT_BENCHMARK_VALIDATION_RECEIPT_V1",
        "status": "PASS",
        "result_path": str(args.result),
        "result_sha256": sha256_file(args.result),
        "git_sha": args.expected_sha,
        "result_class": args.expected_class,
        "case_count": len(cases),
        "case_names": names,
        "accepted_fixture_count": equivalence["accepted_fixture_count"],
        "malformed_fixture_count": equivalence["malformed_fixture_count"],
        "candidate_over_current": candidate / current,
        "single_reader_parse_over_per_record": parse_candidate / parse_current,
        "production_code_changed": False,
        "performance_gate_applied": False,
    }
    args.receipt.parent.mkdir(parents=True, exist_ok=True)
    args.receipt.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")

    print("STATUS=PASS")
    print(f"CASE_COUNT={len(cases)}")
    print(f"CANDIDATE_OVER_CURRENT={candidate / current:.6f}x")
    print(f"SINGLE_READER_PARSE_OVER_PER_RECORD={parse_candidate / parse_current:.6f}x")
    print(f"RECEIPT={args.receipt}")
    print("FINAL_MARKER=PASS_VALIDATE_PHASE8C1_V07_LOAD_COMPONENT_BENCHMARK_V01")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
