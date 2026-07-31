from __future__ import annotations

from collections import defaultdict
import hashlib
import heapq
import json
from typing import Sequence

from .model import Node, Trace, TraceResult


def normalize_key(text: str) -> str:
    return "".join(character.lower() for character in text if character.isalnum())


def find_column(header: Sequence[str], names: Sequence[str], required: bool = True) -> int | None:
    normalized = [normalize_key(name) for name in header]
    wanted = {normalize_key(name) for name in names}
    for index, key in enumerate(normalized):
        if key in wanted:
            return index
    if required:
        raise KeyError(f"missing required column; expected one of {list(names)}")
    return None


def parse_int(value: str) -> int | None:
    value = value.strip()
    if not value:
        return None
    try:
        return int(value)
    except ValueError:
        try:
            return int(float(value))
        except ValueError:
            return None


def default_structural_columns(header: Sequence[str]) -> list[int]:
    preferred = {
        "name", "kind", "status", "statuscode", "service", "servicename",
        "tool", "toolname", "model", "modelname", "operation", "operationname",
        "contextscopename",
    }
    result = [index for index, name in enumerate(header) if normalize_key(name) in preferred]
    if result:
        return result
    excluded = {
        "traceid", "spanid", "parentspanid", "starttimeunixnano",
        "endtimeunixnano", "starttime", "endtime", "duration",
    }
    return [index for index, name in enumerate(header) if normalize_key(name) not in excluded][:8]


def topological_order(count: int, edges: list[set[int]], indegree: list[int], priority) -> list[int] | None:
    heap: list[tuple[object, int]] = []
    current = list(indegree)
    for node in range(count):
        if current[node] == 0:
            heapq.heappush(heap, (priority(node), node))
    result: list[int] = []
    while heap:
        _, node = heapq.heappop(heap)
        result.append(node)
        for target in edges[node]:
            current[target] -= 1
            if current[target] == 0:
                heapq.heappush(heap, (priority(target), target))
    return result if len(result) == count else None


def reachability(edges: list[set[int]]) -> list[set[int]]:
    result: list[set[int]] = []
    for source in range(len(edges)):
        seen = set(edges[source])
        stack = list(seen)
        while stack:
            node = stack.pop()
            for target in edges[node]:
                if target not in seen:
                    seen.add(target)
                    stack.append(target)
        result.append(seen)
    return result


def analyze_trace(
    trace: Trace,
    header: Sequence[str],
    structural_columns: Sequence[int],
    independence: str,
    resource_columns: Sequence[int] = (),
) -> TraceResult:
    nodes = trace.nodes
    count = len(nodes)
    span_col = find_column(header, ["span_id", "spanid"])
    parent_col = find_column(header, ["parent_span_id", "parentspanid"], required=False)
    start_col = find_column(header, ["start_time_unix_nano", "starttimeunixnano", "start_time"], required=False)
    end_col = find_column(header, ["end_time_unix_nano", "endtimeunixnano", "end_time"], required=False)

    by_span = {node.fields[span_col].strip(): index for index, node in enumerate(nodes)}
    edges = [set() for _ in nodes]
    indegree = [0] * count
    edge_counts = {"parent": 0, "time": 0, "resource": 0}

    def add_edge(source: int, target: int, kind: str) -> None:
        if source == target or target in edges[source]:
            return
        edges[source].add(target)
        indegree[target] += 1
        edge_counts[kind] += 1

    if parent_col is not None:
        for child, node in enumerate(nodes):
            parent = by_span.get(node.fields[parent_col].strip())
            if parent is not None:
                add_edge(parent, child, "parent")

    starts = [parse_int(node.fields[start_col]) if start_col is not None else None for node in nodes]
    ends = [parse_int(node.fields[end_col]) if end_col is not None else None for node in nodes]
    if independence in {"temporal", "strict"} and start_col is not None and end_col is not None:
        for first in range(count):
            for second in range(first + 1, count):
                if None in (starts[first], ends[first], starts[second], ends[second]):
                    continue
                if ends[first] <= starts[second]:
                    add_edge(first, second, "time")
                elif ends[second] <= starts[first]:
                    add_edge(second, first, "time")

    if independence == "strict" and resource_columns:
        signatures = [tuple(node.fields[index] for index in resource_columns) for node in nodes]
        for first in range(count):
            if not any(signatures[first]):
                continue
            for second in range(first + 1, count):
                if signatures[first] == signatures[second]:
                    add_edge(first, second, "resource")

    source_topological = all(source < target for source, targets in enumerate(edges) for target in targets)
    if not source_topological:
        return TraceResult(trace.trace_id, nodes, nodes, tuple(range(1, count + 1)), tuple([-1] * count), tuple(), "", 0, 0, 0, edge_counts["parent"], edge_counts["time"], edge_counts["resource"], False, False, "source order violates inferred dependencies")

    labels = [tuple(node.fields[index] for index in structural_columns) for node in nodes]
    signatures = [hashlib.sha256(json.dumps(label, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest() for label in labels]
    for _ in range(max(2, count)):
        updated = []
        for node in range(count):
            children = sorted(signatures[target] for target in edges[node])
            payload = [labels[node], children]
            updated.append(hashlib.sha256(json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest())
        if updated == signatures:
            break
        signatures = updated

    canonical = topological_order(count, edges, indegree, lambda node: (signatures[node], labels[node], node))
    if canonical is None:
        return TraceResult(trace.trace_id, nodes, nodes, tuple(range(1, count + 1)), tuple([-1] * count), tuple(), "", 0, 0, 0, edge_counts["parent"], edge_counts["time"], edge_counts["resource"], True, False, "dependency graph contains a cycle")

    reachable = reachability(edges)
    comparable = independent = 0
    for first in range(count):
        for second in range(first + 1, count):
            if second in reachable[first] or first in reachable[second]:
                comparable += 1
            else:
                independent += 1

    current = list(range(count))
    swaps = 0
    for target_position, desired in enumerate(canonical):
        current_position = current.index(desired, target_position)
        while current_position > target_position:
            left = current[current_position - 1]
            right = current[current_position]
            if right in reachable[left] or left in reachable[right]:
                return TraceResult(trace.trace_id, nodes, nodes, tuple(range(1, count + 1)), tuple([-1] * count), tuple(), "", independent, comparable, swaps, edge_counts["parent"], edge_counts["time"], edge_counts["resource"], True, False, "canonicalization would swap dependent operations")
            current[current_position - 1], current[current_position] = current[current_position], current[current_position - 1]
            current_position -= 1
            swaps += 1

    canonical_position = {node: position for position, node in enumerate(canonical)}
    arrangement = tuple(canonical_position[source] + 1 for source in range(count))
    parent_positions: list[int] = []
    for node in canonical:
        parent_position = -1
        if parent_col is not None:
            parent = by_span.get(nodes[node].fields[parent_col].strip())
            if parent is not None:
                parent_position = canonical_position[parent]
        parent_positions.append(parent_position)
    structural_rows = tuple(tuple(nodes[node].fields[index] for index in structural_columns) for node in canonical)
    fingerprint_payload = [structural_rows, parent_positions]
    fingerprint = hashlib.sha256(json.dumps(fingerprint_payload, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest()
    return TraceResult(
        trace.trace_id,
        nodes,
        [nodes[node] for node in canonical],
        arrangement,
        tuple(parent_positions),
        structural_rows,
        fingerprint,
        independent,
        comparable,
        swaps,
        edge_counts["parent"],
        edge_counts["time"],
        edge_counts["resource"],
        True,
        True,
        None,
    )


def group_traces(header: Sequence[str], rows: list[Node]) -> tuple[list[Trace], bool]:
    trace_col = find_column(header, ["trace_id", "traceid"])
    groups: dict[str, list[Node]] = defaultdict(list)
    order: list[str] = []
    seen_closed: set[str] = set()
    current: str | None = None
    contiguous = True
    for node in rows:
        trace_id = node.fields[trace_col].strip()
        if not trace_id:
            raise ValueError("empty trace_id")
        if trace_id != current:
            if trace_id in seen_closed:
                contiguous = False
            if current is not None:
                seen_closed.add(current)
            current = trace_id
        if trace_id not in groups:
            order.append(trace_id)
        groups[trace_id].append(node)
    return [Trace(trace_id, groups[trace_id]) for trace_id in order], contiguous
