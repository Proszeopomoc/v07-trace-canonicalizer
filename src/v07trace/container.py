from __future__ import annotations

import gzip
import hashlib
import json
import lzma
from pathlib import Path

from .binary import add_blob, read_blob, read_uvarint, uvarint
from .canonical import analyze_trace, default_structural_columns, find_column, group_traces
from .csvlex import parse_record, split_csv_records
from .model import Node, TraceResult
from .sidecar import decode_normal_form, encode_normal_form

try:
    import zstandard as zstd
except Exception:  # pragma: no cover
    zstd = None

MAGIC = b"V07TRACE1\0"


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def compress(codec: str, data: bytes) -> bytes:
    if codec == "none": return data
    if codec == "lzma": return lzma.compress(data, preset=9)
    if codec == "gzip": return gzip.compress(data, compresslevel=9, mtime=0)
    if codec == "zstd":
        if zstd is None: raise RuntimeError("zstandard is not installed")
        return zstd.ZstdCompressor(level=19).compress(data)
    raise ValueError(f"unsupported codec: {codec}")


def decompress(codec: str, data: bytes) -> bytes:
    if codec == "none": return data
    if codec == "lzma": return lzma.decompress(data)
    if codec == "gzip": return gzip.decompress(data)
    if codec == "zstd":
        if zstd is None: raise RuntimeError("zstandard is not installed")
        return zstd.ZstdDecompressor().decompress(data)
    raise ValueError(f"unsupported codec: {codec}")


def load_csv(raw: bytes) -> tuple[bytes, tuple[str, ...], list[Node]]:
    records = split_csv_records(raw)
    if len(records) < 2:
        raise ValueError("CSV needs a header and at least one data row")
    header = parse_record(records[0])
    nodes: list[Node] = []
    for index, record in enumerate(records[1:]):
        fields = parse_record(record)
        if len(fields) != len(header):
            raise ValueError(f"row {index + 2} has {len(fields)} fields; expected {len(header)}")
        nodes.append(Node(index, fields, record))
    return records[0].raw, header, nodes


def analyze(raw: bytes, independence: str = "temporal", structural_names: list[str] | None = None, resource_names: list[str] | None = None) -> tuple[dict, list[TraceResult], bytes, tuple[str, ...], bool]:
    header_raw, header, nodes = load_csv(raw)
    traces, contiguous = group_traces(header, nodes)
    if structural_names:
        structural = [find_column(header, [name]) for name in structural_names]
    else:
        structural = default_structural_columns(header)
    resources = [find_column(header, [name]) for name in (resource_names or [])]
    results = [analyze_trace(trace, header, structural, independence, resources) for trace in traces]
    accepted = [result for result in results if result.accepted]
    report = {
        "schema": "V07_TRACE_ANALYSIS_V1",
        "trace_count": len(results),
        "span_count": len(nodes),
        "accepted_trace_count": len(accepted),
        "rejected_trace_count": len(results) - len(accepted),
        "singleton_trace_count": sum(len(result.source_nodes) == 1 for result in results),
        "nonidentity_trace_count": sum(result.arrangement != tuple(range(1, len(result.arrangement) + 1)) for result in accepted),
        "independent_pair_count": sum(result.independent_pair_count for result in accepted),
        "comparable_pair_count": sum(result.comparable_pair_count for result in accepted),
        "adjacent_swap_count": sum(result.swap_count for result in accepted),
        "parent_edge_count": sum(result.parent_edge_count for result in accepted),
        "time_edge_count": sum(result.time_edge_count for result in accepted),
        "resource_edge_count": sum(result.resource_edge_count for result in accepted),
        "canonical_class_count": len({result.fingerprint for result in accepted}),
        "trace_blocks_contiguous": contiguous,
        "independence": independence,
        "structural_columns": [header[index] for index in structural],
        "resource_columns": [header[index] for index in resources],
    }
    return report, results, header_raw, header, contiguous


def make_archive(raw: bytes, codec: str, independence: str, structural_names: list[str] | None = None, resource_names: list[str] | None = None) -> tuple[bytes, dict]:
    report, results, header_raw, header, contiguous = analyze(raw, independence, structural_names, resource_names)
    if not contiguous:
        raise ValueError("exact pack requires contiguous trace blocks")
    if any(not result.accepted for result in results):
        reasons = sorted({result.rejection_reason for result in results if not result.accepted})
        raise ValueError(f"cannot exact-pack rejected traces: {reasons}")
    inner = bytearray(b"V07I1")
    add_blob(inner, header_raw)
    inner += uvarint(len(results))
    sidecar_bytes = 0
    for result in results:
        add_blob(inner, result.trace_id.encode("utf-8"))
        inner += uvarint(len(result.canonical_nodes))
        for node in result.canonical_nodes:
            add_blob(inner, node.raw_record.raw)
        sidecar = encode_normal_form(result.arrangement)
        sidecar_bytes += len(sidecar)
        add_blob(inner, sidecar)
    compressed = compress(codec, bytes(inner))
    metadata = {
        "schema": "V07_TRACE_CONTAINER_V1",
        "version": "0.1.0",
        "codec": codec,
        "original_bytes": len(raw),
        "original_sha256": sha256(raw),
        "inner_bytes": len(inner),
        "compressed_payload_bytes": len(compressed),
        "v07_sidecar_bytes_before_backend": sidecar_bytes,
        "analysis": report,
    }
    out = bytearray(MAGIC)
    add_blob(out, json.dumps(metadata, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode())
    add_blob(out, compressed)
    metadata["archive_bytes"] = len(out)
    return bytes(out), metadata


def unpack_archive(blob: bytes) -> tuple[bytes, dict]:
    if not blob.startswith(MAGIC):
        raise ValueError("not a V07 trace archive")
    pos = len(MAGIC)
    metadata_blob, pos = read_blob(blob, pos)
    compressed, pos = read_blob(blob, pos)
    if pos != len(blob):
        raise ValueError("archive trailing bytes")
    metadata = json.loads(metadata_blob)
    inner = decompress(metadata["codec"], compressed)
    if not inner.startswith(b"V07I1"):
        raise ValueError("bad V07 inner payload")
    pos = 5
    header_raw, pos = read_blob(inner, pos)
    trace_count, pos = read_uvarint(inner, pos)
    out = bytearray(header_raw)
    for _ in range(trace_count):
        _trace_id, pos = read_blob(inner, pos)
        count, pos = read_uvarint(inner, pos)
        canonical_records: list[bytes] = []
        for _ in range(count):
            record, pos = read_blob(inner, pos)
            canonical_records.append(record)
        sidecar, pos = read_blob(inner, pos)
        arrangement = decode_normal_form(sidecar, count)
        out += b"".join(canonical_records[index - 1] for index in arrangement)
    if pos != len(inner):
        raise ValueError("V07 inner trailing bytes")
    raw = bytes(out)
    if len(raw) != int(metadata["original_bytes"]):
        raise ValueError("restored byte count mismatch")
    if sha256(raw) != metadata["original_sha256"]:
        raise ValueError("restored SHA-256 mismatch")
    return raw, metadata
