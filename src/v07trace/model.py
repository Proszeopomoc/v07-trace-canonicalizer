from __future__ import annotations

from dataclasses import dataclass
from typing import Sequence

from .csvlex import RawRecord


@dataclass
class Node:
    source_index: int
    fields: tuple[str, ...]
    raw_record: RawRecord


@dataclass
class Trace:
    trace_id: str
    nodes: list[Node]


@dataclass
class TraceResult:
    trace_id: str
    source_nodes: list[Node]
    canonical_nodes: list[Node]
    arrangement: tuple[int, ...]
    parent_canonical: tuple[int, ...]
    structural_rows: tuple[tuple[str, ...], ...]
    fingerprint: str
    independent_pair_count: int
    comparable_pair_count: int
    swap_count: int
    parent_edge_count: int
    time_edge_count: int
    resource_edge_count: int
    source_order_topological: bool
    accepted: bool
    rejection_reason: str | None = None
