#!/usr/bin/env python3
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from typing import Any

EXPECTED_CASES = [
    "csv_record_split",
    "csv_load_baseline",
    "csv_load_production",
    "csv_load_and_group_baseline",
    "csv_load_and_group_production",
]


def require(condition: bool, marker: str) -> None:
    if not condition:
        raise SystemExit(f"VALIDATION_FAIL={marker}")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest().upper()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--result", required=True, type=Path)
    parser.add_argument("--receipt", required=True, type=Path)
    parser.add_argument("--expected-sha", required=True)
    parser.add_argument("--expected-class", required=True)
    parser.add_argument("--expected-samples", type=int, default=7)
    parser.add_argument("--expected-target-mib", type=int, default=4)
    parser.add_argument("--minimum-load-speedup", type=float, default=1.20)
    parser.add_argument("--minimum-full-speedup", type=float, default=1.10)
    args = parser.parse_args()

    data: dict[str, Any] = json.loads(args.result.read_text(encoding="utf-8"))

    require(
        data.get("schema")
        == "PHASE8C2_V07_LOAD_CSV_PRODUCTION_PATCH_RESULT_V2",
        "SCHEMA",
    )
    require(data.get("status") == "PASS", "STATUS")
    require(data.get("engine") == "v07", "ENGINE")
    require(data.get("git_sha") == args.expected_sha, "GIT_SHA")
    require(data.get("result_class") == args.expected_class, "RESULT_CLASS")
    require(data.get("sample_count") == args.expected_samples, "SAMPLE_COUNT")
    require(
        data.get("target_mib_per_case") == args.expected_target_mib,
        "TARGET_MIB",
    )

    equivalence = data.get("equivalence", {})
    require(equivalence.get("all_equivalent") is True, "EQUIVALENCE")
    require(
        equivalence.get("repository_fixture_count") == 5,
        "REPOSITORY_FIXTURE_COUNT",
    )
    require(equivalence.get("directed_case_count") == 33, "DIRECTED_CASE_COUNT")
    require(
        equivalence.get("generated_valid_count") == 512,
        "GENERATED_VALID_COUNT",
    )
    require(
        equivalence.get("exhaustive_small_ascii_count") == 3906,
        "EXHAUSTIVE_SMALL_ASCII_COUNT",
    )
    require(
        equivalence.get("invalid_utf8_position_count") == 50,
        "INVALID_UTF8_POSITION_COUNT",
    )
    require(equivalence.get("total_case_count") == 4506, "TOTAL_CASE_COUNT")
    require(
        equivalence.get("integration_test_exhaustive_count") == 19531,
        "INTEGRATION_TEST_EXHAUSTIVE_COUNT",
    )
    require(
        equivalence.get("comparison")
        == "EXACT_RESULT_INCLUDING_ERROR_VARIANT_FIELDS_AND_MESSAGES",
        "COMPARISON_MODE",
    )

    diagnosis = data.get("diagnosis", {})
    require(
        diagnosis.get("production_function_changed") is True,
        "PRODUCTION_FUNCTION_CHANGED",
    )
    require(
        diagnosis.get("changed_function") == "v07_core::load_csv",
        "CHANGED_FUNCTION",
    )
    require(
        diagnosis.get("optimization")
        == "single_csv_reader_with_canonical_record_guard_and_exact_per_record_fallback",
        "OPTIMIZATION",
    )

    load_speedup = float(diagnosis.get("production_over_baseline", 0.0))
    full_speedup = float(
        diagnosis.get("production_full_pipeline_over_baseline", 0.0)
    )
    require(load_speedup >= args.minimum_load_speedup, "LOAD_SPEEDUP_GATE")
    require(full_speedup >= args.minimum_full_speedup, "FULL_SPEEDUP_GATE")
    require(diagnosis.get("load_speedup_gate_pass") is True, "LOAD_GATE_FLAG")
    require(
        diagnosis.get("full_pipeline_speedup_gate_pass") is True,
        "FULL_GATE_FLAG",
    )
    require(
        diagnosis.get("fallback_preserves_edge_error_semantics") is True,
        "FALLBACK_SEMANTICS",
    )
    require(
        diagnosis.get("canonical_record_guard_enabled") is True,
        "CANONICAL_RECORD_GUARD",
    )
    require(
        diagnosis.get("noncanonical_and_empty_records_use_locked_fallback")
        is True,
        "NONCANONICAL_FALLBACK",
    )

    claims = data.get("claims", {})
    require(
        claims.get("production_patch_under_test") is True,
        "PATCH_UNDER_TEST",
    )
    require(
        claims.get("production_patch_merge_authorized_by_this_result_alone")
        is False,
        "SINGLE_RESULT_AUTHORIZATION",
    )
    require(
        claims.get("official_large_file_throughput") is False,
        "LARGE_FILE_CLAIM",
    )
    require(claims.get("large_single_file") is False, "LARGE_SINGLE_FILE")
    require(
        claims.get("filesystem_io_measured") is False,
        "FILESYSTEM_IO_CLAIM",
    )

    cases = data.get("cases")
    require(isinstance(cases, list), "CASES_TYPE")
    names = [case.get("name") for case in cases]
    require(names == EXPECTED_CASES, "CASE_NAMES")

    for case in cases:
        name = str(case.get("name"))
        require(case.get("sample_count") == args.expected_samples, f"{name}_SAMPLES")
        samples = case.get("sample_seconds")
        require(
            isinstance(samples, list) and len(samples) == args.expected_samples,
            f"{name}_SAMPLE_LIST",
        )
        throughput = case.get("median_denominator_mib_per_second")
        require(
            isinstance(throughput, (int, float)) and throughput > 0,
            f"{name}_THROUGHPUT",
        )

    receipt = {
        "schema": "PHASE8C2_V07_LOAD_CSV_PRODUCTION_PATCH_VALIDATION_V2",
        "status": "PASS",
        "result": str(args.result),
        "result_sha256": sha256_file(args.result),
        "git_sha": args.expected_sha,
        "result_class": args.expected_class,
        "case_count": len(cases),
        "equivalence_total_case_count": equivalence["total_case_count"],
        "integration_test_exhaustive_count": equivalence[
            "integration_test_exhaustive_count"
        ],
        "production_over_baseline": load_speedup,
        "full_pipeline_over_baseline": full_speedup,
        "minimum_load_speedup": args.minimum_load_speedup,
        "minimum_full_speedup": args.minimum_full_speedup,
        "load_speedup_gate_pass": True,
        "full_pipeline_speedup_gate_pass": True,
        "production_code_changed": True,
        "large_file_claim": False,
    }
    args.receipt.parent.mkdir(parents=True, exist_ok=True)
    args.receipt.write_text(
        json.dumps(receipt, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )

    print("STATUS=PASS")
    print(f"CASE_COUNT={len(cases)}")
    print(f"EQUIVALENCE_TOTAL_CASE_COUNT={equivalence['total_case_count']}")
    print(
        "INTEGRATION_TEST_EXHAUSTIVE_COUNT="
        f"{equivalence['integration_test_exhaustive_count']}"
    )
    print(f"PRODUCTION_OVER_BASELINE={load_speedup:.6f}x")
    print(f"FULL_PIPELINE_OVER_BASELINE={full_speedup:.6f}x")
    print("LOAD_SPEEDUP_GATE_PASS=True")
    print("FULL_PIPELINE_SPEEDUP_GATE_PASS=True")
    print(f"RECEIPT={args.receipt}")
    print(
        "FINAL_MARKER="
        "PASS_VALIDATE_PHASE8C2_V07_LOAD_CSV_PRODUCTION_PATCH_V02"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
