#!/usr/bin/env python3
from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
from typing import Any


EXPECTED_CASES = {
    "g123": {
        "raw_container_parse",
        "raw_archive_restore",
        "raw_sha256",
        "lines_container_parse",
        "lines_archive_restore",
        "lines_sha256",
        "jsonl_container_parse",
        "jsonl_archive_restore",
        "jsonl_sha256",
        "csv_container_parse",
        "csv_archive_restore",
        "csv_sha256",
    },
    "v07": {
        "csv_record_split",
        "csv_load",
        "archive_restore",
        "restored_csv_sha256",
    },
}


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest().upper()


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def positive_finite(value: Any, label: str) -> None:
    require(isinstance(value, (int, float)), f"{label} must be numeric")
    require(math.isfinite(float(value)), f"{label} must be finite")
    require(float(value) > 0.0, f"{label} must be positive")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--result", type=Path, required=True)
    parser.add_argument("--receipt", type=Path, required=True)
    parser.add_argument("--engine", choices=sorted(EXPECTED_CASES), required=True)
    parser.add_argument("--expected-sha", required=True)
    parser.add_argument("--expected-class", required=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    result = json.loads(args.result.read_text(encoding="utf-8"))

    require(
        result.get("schema") == "PHASE8_RUST_NATIVE_THROUGHPUT_RESULT_V1",
        "unexpected result schema",
    )
    require(result.get("status") == "PASS", "result status is not PASS")
    require(result.get("engine") == args.engine, "engine mismatch")
    require(result.get("git_sha") == args.expected_sha, "Git SHA mismatch")
    require(
        result.get("result_class") == args.expected_class,
        "result class mismatch",
    )
    require(
        result.get("method") == "REPEATED_COMPATIBILITY_FIXTURE_REPLAY",
        "method mismatch",
    )
    require(
        result.get("claims", {}).get("official_production_throughput") is False,
        "official throughput claim must be false",
    )
    require(
        result.get("claims", {}).get("large_single_archive_scaling") is False,
        "large archive scaling claim must be false",
    )

    cases = result.get("cases")
    require(isinstance(cases, list), "cases must be a list")
    names = {case.get("name") for case in cases}
    require(names == EXPECTED_CASES[args.engine], f"case set mismatch: {names}")

    sample_count = result.get("sample_count")
    require(isinstance(sample_count, int) and sample_count >= 3, "invalid sample count")

    for case in cases:
        name = case["name"]
        require(case.get("sample_count") == sample_count, f"{name}: sample count mismatch")
        samples = case.get("sample_seconds")
        require(isinstance(samples, list), f"{name}: samples must be a list")
        require(len(samples) == sample_count, f"{name}: sample list length mismatch")
        for index, sample in enumerate(samples):
            positive_finite(sample, f"{name}.sample_seconds[{index}]")
        for field in (
            "median_wall_seconds",
            "median_operations_per_second",
            "median_denominator_mib_per_second",
        ):
            positive_finite(case.get(field), f"{name}.{field}")
        require(
            isinstance(case.get("operations_per_sample"), int)
            and case["operations_per_sample"] > 0,
            f"{name}: invalid operations_per_sample",
        )

    receipt = {
        "schema": "PHASE8_RUST_NATIVE_THROUGHPUT_VALIDATION_RECEIPT_V1",
        "status": "PASS",
        "engine": args.engine,
        "validated_sha": args.expected_sha,
        "result_class": args.expected_class,
        "result": str(args.result),
        "result_sha256": sha256_file(args.result),
        "case_count": len(cases),
        "case_names": sorted(names),
        "runner": result.get("runner"),
        "target_mib_per_case": result.get("target_mib_per_case"),
        "sample_count": sample_count,
        "official_production_throughput": False,
        "large_single_archive_scaling": False,
        "next_action": (
            "Use GitHub-hosted results only for regression comparison; "
            "run the self-hosted profile after registering the benchmark runner."
        ),
    }

    args.receipt.parent.mkdir(parents=True, exist_ok=True)
    args.receipt.write_text(
        json.dumps(receipt, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
        newline="\n",
    )

    print("STATUS=PASS")
    print(f"ENGINE={args.engine}")
    print(f"CASE_COUNT={len(cases)}")
    print(f"RESULT_SHA256={receipt['result_sha256']}")
    print(f"RECEIPT={args.receipt}")
    print("FINAL_MARKER=PASS_VALIDATE_PHASE8_RUST_NATIVE_THROUGHPUT_V01")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
