from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
import lzma
import os
import platform
import statistics
import sys
import time
from pathlib import Path

from v07trace.container import analyze, make_archive, unpack_archive

try:
    import zstandard as zstd
except Exception:  # pragma: no cover
    zstd = None


PERMUTATIONS = (
    ("search", "read", "validate"),
    ("search", "validate", "read"),
    ("read", "search", "validate"),
    ("read", "validate", "search"),
    ("validate", "search", "read"),
    ("validate", "read", "search"),
)


def generate_trace_csv(trace_count: int) -> bytes:
    stream = io.StringIO(newline="")
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(
        [
            "trace_id",
            "span_id",
            "parent_span_id",
            "name",
            "status",
            "start_time_unix_nano",
            "end_time_unix_nano",
            "resource",
        ]
    )

    for trace_index in range(trace_count):
        trace_id = f"T{trace_index:09d}"
        root = f"{trace_id}-root"
        child_ids = {
            "search": f"{trace_id}-search",
            "read": f"{trace_id}-read",
            "validate": f"{trace_id}-validate",
        }
        order = PERMUTATIONS[trace_index % len(PERMUTATIONS)]
        writer.writerow([trace_id, root, "", "root", "ok", 0, 10, "workflow"])
        for operation in order:
            writer.writerow(
                [
                    trace_id,
                    child_ids[operation],
                    root,
                    operation,
                    "ok",
                    10,
                    20,
                    operation,
                ]
            )
        writer.writerow(
            [trace_id, f"{trace_id}-join", child_ids["search"], "join", "ok", 20, 30, "workflow"]
        )
        writer.writerow(
            [trace_id, f"{trace_id}-finish", f"{trace_id}-join", "finish", "ok", 30, 40, "workflow"]
        )

    return stream.getvalue().encode("utf-8")


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sample_stats(values: list[float]) -> dict[str, float]:
    return {
        "median": statistics.median(values),
        "min": min(values),
        "max": max(values),
        "mean": statistics.mean(values),
        "stdev": statistics.stdev(values) if len(values) > 1 else 0.0,
    }


def compress_raw(codec: str, raw: bytes) -> bytes:
    if codec == "lzma":
        return lzma.compress(raw, preset=9)
    if codec == "zstd":
        if zstd is None:
            raise RuntimeError("zstandard unavailable")
        return zstd.ZstdCompressor(level=19).compress(raw)
    raise ValueError(codec)


def run_analysis(raw: bytes, repetitions: int) -> tuple[dict, dict]:
    report, results, *_ = analyze(raw, "temporal", ["name", "status"], None)
    if report["rejected_trace_count"]:
        raise RuntimeError("warm-up rejected traces")

    timings: list[float] = []
    final_report = report
    for _ in range(repetitions):
        start = time.perf_counter()
        final_report, results, *_ = analyze(raw, "temporal", ["name", "status"], None)
        timings.append(time.perf_counter() - start)
        if final_report["rejected_trace_count"]:
            raise RuntimeError("analysis rejected traces")

    return final_report, sample_stats(timings)


def run_pack(raw: bytes, codec: str, repetitions: int) -> dict:
    archive, metadata = make_archive(raw, codec, "temporal", ["name", "status"], None)
    restored, _ = unpack_archive(archive)
    if restored != raw:
        raise RuntimeError(f"warm-up roundtrip failed: {codec}")

    pack_seconds: list[float] = []
    unpack_seconds: list[float] = []
    sizes: list[int] = []
    final_metadata = metadata

    for _ in range(repetitions):
        start = time.perf_counter()
        archive, final_metadata = make_archive(
            raw, codec, "temporal", ["name", "status"], None
        )
        pack_seconds.append(time.perf_counter() - start)

        start = time.perf_counter()
        restored, restored_metadata = unpack_archive(archive)
        unpack_seconds.append(time.perf_counter() - start)

        if restored != raw:
            raise RuntimeError(f"roundtrip failed: {codec}")
        if restored_metadata["original_sha256"] != sha256(raw):
            raise RuntimeError(f"SHA metadata mismatch: {codec}")
        sizes.append(len(archive))

    return {
        "codec": codec,
        "archive_bytes": int(statistics.median(sizes)),
        "raw_codec_bytes": len(compress_raw(codec, raw)),
        "v07_vs_raw_codec_percent": 100.0
        * (len(compress_raw(codec, raw)) - statistics.median(sizes))
        / len(compress_raw(codec, raw)),
        "pack_seconds": sample_stats(pack_seconds),
        "unpack_seconds": sample_stats(unpack_seconds),
        "v07_sidecar_bytes_before_backend": final_metadata[
            "v07_sidecar_bytes_before_backend"
        ],
        "byte_exact_roundtrip": True,
    }


def write_csv_report(path: Path, packs: list[dict]) -> None:
    with path.open("w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle, lineterminator="\n")
        writer.writerow(
            [
                "codec",
                "archive_bytes",
                "raw_codec_bytes",
                "v07_vs_raw_codec_percent",
                "pack_seconds_median",
                "unpack_seconds_median",
                "v07_sidecar_bytes_before_backend",
                "byte_exact_roundtrip",
            ]
        )
        for item in packs:
            writer.writerow(
                [
                    item["codec"],
                    item["archive_bytes"],
                    item["raw_codec_bytes"],
                    f'{item["v07_vs_raw_codec_percent"]:.9f}',
                    f'{item["pack_seconds"]["median"]:.9f}',
                    f'{item["unpack_seconds"]["median"]:.9f}',
                    item["v07_sidecar_bytes_before_backend"],
                    item["byte_exact_roundtrip"],
                ]
            )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--traces", type=int, default=10_000)
    parser.add_argument("--repetitions", type=int, default=5)
    parser.add_argument("--output", type=Path, default=Path("benchmark-results"))
    args = parser.parse_args()

    if args.traces < 1:
        raise SystemExit("--traces must be positive")
    if args.repetitions < 3:
        raise SystemExit("--repetitions must be at least 3")

    args.output.mkdir(parents=True, exist_ok=True)
    raw = generate_trace_csv(args.traces)
    analysis_report, analysis_seconds = run_analysis(raw, args.repetitions)
    codecs = ["lzma"] + (["zstd"] if zstd is not None else [])
    packs = [run_pack(raw, codec, args.repetitions) for codec in codecs]

    report = {
        "schema": "V07_REFERENCE_BENCHMARK_V1",
        "benchmark_scope": "in-memory analysis and exact pack/unpack; corpus generation and disk I/O excluded",
        "trace_count": args.traces,
        "span_count": analysis_report["span_count"],
        "repetitions": args.repetitions,
        "warmup_runs": 1,
        "input_bytes": len(raw),
        "input_sha256": sha256(raw),
        "platform": {
            "system": platform.system(),
            "release": platform.release(),
            "machine": platform.machine(),
            "processor": platform.processor(),
            "python": sys.version,
            "cpu_count": os.cpu_count(),
        },
        "analysis": analysis_report,
        "analysis_seconds": analysis_seconds,
        "packs": packs,
        "all_roundtrips_exact": all(item["byte_exact_roundtrip"] for item in packs),
    }

    (args.output / "benchmark_results.json").write_text(
        json.dumps(report, indent=2, sort_keys=True), encoding="utf-8"
    )
    write_csv_report(args.output / "benchmark_results.csv", packs)
    (args.output / "system_info.txt").write_text(
        json.dumps(report["platform"], indent=2, sort_keys=True), encoding="utf-8"
    )

    print(json.dumps(report, indent=2, sort_keys=True))
    print("FINAL_MARKER=PASS_V07_REFERENCE_BENCHMARK_V1")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
