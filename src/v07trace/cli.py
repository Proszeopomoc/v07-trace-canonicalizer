from __future__ import annotations

import argparse
import csv
import io
import json
from pathlib import Path
import tempfile

from .container import analyze, make_archive, unpack_archive


def names(value: str | None) -> list[str] | None:
    return [item.strip() for item in value.split(",") if item.strip()] if value else None


def detailed_report(report: dict, results) -> dict:
    return {
        **report,
        "traces": [
            {
                "trace_id": result.trace_id,
                "span_count": len(result.source_nodes),
                "accepted": result.accepted,
                "rejection_reason": result.rejection_reason,
                "canonical_fingerprint": result.fingerprint,
                "nonidentity": result.arrangement != tuple(range(1, len(result.arrangement) + 1)),
                "arrangement": list(result.arrangement),
                "independent_pairs": result.independent_pair_count,
                "comparable_pairs": result.comparable_pair_count,
                "adjacent_swaps": result.swap_count,
            }
            for result in results
        ],
    }


def command_analyze(args) -> int:
    raw = Path(args.input).read_bytes()
    report, results, _, _, _ = analyze(raw, args.independence, names(args.structural_cols), names(args.resource_cols))
    output = detailed_report(report, results)
    if args.json:
        Path(args.json).write_text(json.dumps(output, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps(output, ensure_ascii=False, indent=2))
    print("FINAL_MARKER=PASS_V07TRACE_ANALYZE")
    return 0


def command_cluster(args) -> int:
    raw = Path(args.input).read_bytes()
    report, results, _, _, _ = analyze(raw, args.independence, names(args.structural_cols), names(args.resource_cols))
    stream = io.StringIO(newline="")
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(["trace_id", "canonical_fingerprint", "span_count", "accepted", "nonidentity", "adjacent_swaps", "rejection_reason"])
    for result in results:
        writer.writerow([result.trace_id, result.fingerprint, len(result.source_nodes), result.accepted, result.arrangement != tuple(range(1, len(result.arrangement) + 1)), result.swap_count, result.rejection_reason or ""])
    Path(args.output).write_text(stream.getvalue(), encoding="utf-8", newline="")
    print(json.dumps(report, ensure_ascii=False, indent=2))
    print("FINAL_MARKER=PASS_V07TRACE_CLUSTER")
    return 0


def command_compare(args) -> int:
    raw = Path(args.input).read_bytes()
    _, results, _, _, _ = analyze(raw, args.independence, names(args.structural_cols), names(args.resource_cols))
    by_id = {result.trace_id: result for result in results}
    first = by_id.get(args.trace_a)
    second = by_id.get(args.trace_b)
    if first is None or second is None:
        raise SystemExit("one or both trace IDs were not found")
    result = {
        "trace_a": args.trace_a,
        "trace_b": args.trace_b,
        "both_accepted": first.accepted and second.accepted,
        "same_canonical_fingerprint": bool(first.fingerprint) and first.fingerprint == second.fingerprint,
        "fingerprint_a": first.fingerprint,
        "fingerprint_b": second.fingerprint,
        "swaps_a": first.swap_count,
        "swaps_b": second.swap_count,
    }
    print(json.dumps(result, indent=2))
    print("FINAL_MARKER=PASS_V07TRACE_COMPARE")
    return 0


def command_canonicalize(args) -> int:
    raw = Path(args.input).read_bytes()
    report, results, header_raw, _, contiguous = analyze(raw, args.independence, names(args.structural_cols), names(args.resource_cols))
    if any(not result.accepted for result in results):
        raise SystemExit("some traces were rejected; inspect analyze output")
    out = bytearray(header_raw)
    for result in results:
        for node in result.canonical_nodes:
            out += node.raw_record.raw
    Path(args.output).write_bytes(bytes(out))
    print(json.dumps({**report, "output_is_exact_restore": False, "trace_blocks_contiguous": contiguous}, indent=2))
    print("FINAL_MARKER=PASS_V07TRACE_CANONICALIZE")
    return 0


def command_pack(args) -> int:
    raw = Path(args.input).read_bytes()
    archive, metadata = make_archive(raw, args.codec, args.independence, names(args.structural_cols), names(args.resource_cols))
    Path(args.output).write_bytes(archive)
    print(json.dumps(metadata, ensure_ascii=False, indent=2))
    print("FINAL_MARKER=PASS_V07TRACE_PACK")
    return 0


def command_unpack(args) -> int:
    raw, metadata = unpack_archive(Path(args.archive).read_bytes())
    Path(args.output).write_bytes(raw)
    print(f"RESTORED_BYTES={len(raw)}")
    print(f"RESTORED_SHA256={metadata['original_sha256']}")
    print("FINAL_MARKER=PASS_V07TRACE_UNPACK")
    return 0


def command_selftest(_args) -> int:
    raw = (
        b"trace_id,span_id,parent_span_id,name,start_time_unix_nano,end_time_unix_nano\n"
        b"T1,A,,root,0,10\nT1,B,A,search,10,20\nT1,C,A,read,10,20\nT1,D,B,join,20,30\n"
        b"T2,A2,,root,0,10\nT2,C2,A2,read,10,20\nT2,B2,A2,search,10,20\nT2,D2,B2,join,20,30\n"
    )
    report, results, *_ = analyze(raw, "temporal", ["name"], None)
    accepted = [result for result in results if result.accepted]
    if len(accepted) != 2 or accepted[0].fingerprint != accepted[1].fingerprint:
        raise RuntimeError("equivalent trace clustering failed")
    archive, _ = make_archive(raw, "lzma", "temporal", ["name"], None)
    restored, _ = unpack_archive(archive)
    if restored != raw:
        raise RuntimeError("exact archive roundtrip failed")
    print(json.dumps(report, indent=2))
    print("EQUIVALENT_FINGERPRINT=True")
    print("BYTE_EXACT_ROUNDTRIP=True")
    print("FINAL_MARKER=PASS_V07TRACE_SELFTEST")
    return 0


def add_common(parser):
    parser.add_argument("--independence", choices=["parent", "temporal", "strict"], default="temporal")
    parser.add_argument("--structural-cols", help="comma-separated structural columns")
    parser.add_argument("--resource-cols", help="comma-separated resource columns used in strict mode")


def parser() -> argparse.ArgumentParser:
    root = argparse.ArgumentParser(prog="v07trace", description="V07 Trace Canonicalizer")
    sub = root.add_subparsers(dest="command", required=True)
    analyze_p = sub.add_parser("analyze"); analyze_p.add_argument("input"); analyze_p.add_argument("--json"); add_common(analyze_p); analyze_p.set_defaults(func=command_analyze)
    cluster = sub.add_parser("cluster"); cluster.add_argument("input"); cluster.add_argument("output"); add_common(cluster); cluster.set_defaults(func=command_cluster)
    compare = sub.add_parser("compare"); compare.add_argument("input"); compare.add_argument("trace_a"); compare.add_argument("trace_b"); add_common(compare); compare.set_defaults(func=command_compare)
    canonical = sub.add_parser("canonicalize"); canonical.add_argument("input"); canonical.add_argument("output"); add_common(canonical); canonical.set_defaults(func=command_canonicalize)
    pack = sub.add_parser("pack"); pack.add_argument("input"); pack.add_argument("output"); pack.add_argument("--codec", choices=["lzma", "zstd", "gzip", "none"], default="lzma"); add_common(pack); pack.set_defaults(func=command_pack)
    unpack = sub.add_parser("unpack"); unpack.add_argument("archive"); unpack.add_argument("output"); unpack.set_defaults(func=command_unpack)
    selftest = sub.add_parser("selftest"); selftest.set_defaults(func=command_selftest)
    return root


def main(argv: list[str] | None = None) -> int:
    args = parser().parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    raise SystemExit(main())
