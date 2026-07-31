from __future__ import annotations

from dataclasses import dataclass
import heapq
from typing import Iterable

SCHEMA = "ERDOS_UNBOUNDED_PARAMETRIC_NORMALIZER_V07"
LAST_STATS: dict[str, int | bool | str] = {}
COMPLEXITY_MODEL = {
    "prefix_gcd_time": "O(N^2 log N)",
    "prefix_gcd_space": "O(N^2)",
    "normalize_time": "O(L^2 N^2 log N + L^2 N)",
    "normalize_space": "O(L N + N^2)",
    "maximum_supported_N": None,
    "full_factor_family_enumerated": False,
    "full_completion_matrix_materialized": False,
}


@dataclass(frozen=True)
class SignedGenerator:
    index: int
    sign: int


@dataclass(frozen=True)
class NormalForm:
    object_count: int
    macro_power: int
    factors: tuple[tuple[int, ...], ...]


def identity_arrangement(n: int) -> tuple[int, ...]:
    if n < 2:
        raise ValueError("object_count must be at least 2")
    return tuple(range(1, n + 1))


def compose_arrangements(left: tuple[int, ...], right: tuple[int, ...]) -> tuple[int, ...]:
    if len(left) != len(right):
        raise ValueError("arrangement size mismatch")
    return tuple(left[position - 1] for position in right)


def inverse_arrangement(value: tuple[int, ...]) -> tuple[int, ...]:
    result = [0] * len(value)
    for position, label in enumerate(value, 1):
        result[label - 1] = position
    return tuple(result)


def adjacent_arrangement(n: int, index: int) -> tuple[int, ...]:
    if not 1 <= index < n:
        raise ValueError(f"invalid local index {index} for object_count={n}")
    value = list(range(1, n + 1))
    value[index - 1], value[index] = value[index], value[index - 1]
    return tuple(value)


def global_macro(n: int) -> tuple[int, ...]:
    return tuple(range(n, 0, -1))


def inversion_count(value: tuple[int, ...]) -> int:
    n = len(value)
    tree = [0] * (n + 1)

    def add(index: int) -> None:
        while index <= n:
            tree[index] += 1
            index += index & -index

    def prefix_sum(index: int) -> int:
        total = 0
        while index > 0:
            total += tree[index]
            index -= index & -index
        return total

    total = 0
    for seen, label in enumerate(value):
        total += seen - prefix_sum(label)
        add(label)
    return total


def arrangement_length(value: tuple[int, ...]) -> int:
    return inversion_count(value)


def canonical_local_word(value: tuple[int, ...]) -> tuple[int, ...]:
    n = len(value)
    current = list(range(1, n + 1))
    positions = list(range(n))
    word: list[int] = []
    for target_position, label in enumerate(value):
        position = positions[label - 1]
        while position > target_position:
            displaced = current[position - 1]
            word.append(position)
            current[position - 1], current[position] = current[position], current[position - 1]
            positions[label - 1] = position - 1
            positions[displaced - 1] = position
            position -= 1
    if tuple(current) != value:
        raise RuntimeError("canonical local-word construction failed")
    return tuple(word)


def right_completion(value: tuple[int, ...]) -> tuple[int, ...]:
    result = compose_arrangements(inverse_arrangement(value), global_macro(len(value)))
    if compose_arrangements(value, result) != global_macro(len(value)):
        raise RuntimeError("right-completion identity failed")
    return result


def twist(value: tuple[int, ...]) -> tuple[int, ...]:
    macro = global_macro(len(value))
    return compose_arrangements(compose_arrangements(macro, value), macro)


def _inverse_positions(value: tuple[int, ...]) -> tuple[int, ...]:
    return inverse_arrangement(value)


def _allowed_common_inverse_inversions(
    left: tuple[int, ...],
    right: tuple[int, ...],
) -> list[bytearray]:
    if len(left) != len(right):
        raise ValueError("arrangement size mismatch")
    n = len(left)
    left_positions = _inverse_positions(left)
    right_positions = _inverse_positions(right)
    allowed = [bytearray(n + 1) for _ in range(n + 1)]
    pair_checks = 0
    for first in range(1, n + 1):
        row = allowed[first]
        left_first = left_positions[first - 1]
        right_first = right_positions[first - 1]
        for second in range(first + 1, n + 1):
            pair_checks += 1
            if (
                left_first > left_positions[second - 1]
                and right_first > right_positions[second - 1]
            ):
                row[second] = 1
    LAST_STATS["last_allowed_pair_checks"] = pair_checks
    return allowed


def prefix_divides(prefix: tuple[int, ...], value: tuple[int, ...]) -> bool:
    if len(prefix) != len(value):
        return False
    prefix_positions = _inverse_positions(prefix)
    value_positions = _inverse_positions(value)
    n = len(prefix)
    for first in range(n):
        for second in range(first + 1, n):
            if (
                prefix_positions[first] > prefix_positions[second]
                and not value_positions[first] > value_positions[second]
            ):
                return False
    return True


def prefix_quotient(prefix: tuple[int, ...], value: tuple[int, ...]) -> tuple[int, ...]:
    if not prefix_divides(prefix, value):
        raise ValueError("first arrangement is not a prefix divisor")
    quotient = compose_arrangements(inverse_arrangement(prefix), value)
    if compose_arrangements(prefix, quotient) != value:
        raise RuntimeError("prefix quotient reconstruction failed")
    return quotient


def prefix_gcd(left: tuple[int, ...], right: tuple[int, ...]) -> tuple[int, ...]:
    if len(left) != len(right):
        raise ValueError("arrangement size mismatch")
    n = len(left)
    allowed = _allowed_common_inverse_inversions(left, right)
    current = list(range(1, n + 1))
    heap: list[int] = []
    active: set[int] = set()
    heap_pushes = 0
    heap_pops = 0
    successful_swaps = 0

    def valid(position: int) -> bool:
        if position < 0 or position >= n - 1:
            return False
        first = current[position]
        second = current[position + 1]
        return first < second and bool(allowed[first][second])

    def enqueue(position: int) -> None:
        nonlocal heap_pushes
        if valid(position) and position not in active:
            heapq.heappush(heap, position)
            active.add(position)
            heap_pushes += 1

    for position in range(n - 1):
        enqueue(position)

    while heap:
        position = heapq.heappop(heap)
        heap_pops += 1
        active.discard(position)
        if not valid(position):
            continue
        current[position], current[position + 1] = current[position + 1], current[position]
        successful_swaps += 1
        enqueue(position - 1)
        enqueue(position)
        enqueue(position + 1)

    pair_limit = n * (n - 1) // 2
    if successful_swaps > pair_limit:
        raise RuntimeError("prefix-gcd swap bound violated")
    LAST_STATS["last_prefix_gcd_swaps"] = successful_swaps
    LAST_STATS["last_prefix_gcd_heap_pushes"] = heap_pushes
    LAST_STATS["last_prefix_gcd_heap_pops"] = heap_pops
    LAST_STATS["last_prefix_gcd_pair_limit"] = pair_limit
    return tuple(current)


def normalize_factor_pair(
    left: tuple[int, ...],
    right: tuple[int, ...],
) -> tuple[tuple[int, ...], tuple[int, ...], tuple[int, ...]]:
    if len(left) != len(right):
        raise ValueError("arrangement size mismatch")
    transfer = prefix_gcd(right_completion(left), right)
    normalized_left = compose_arrangements(left, transfer)
    normalized_right = prefix_quotient(transfer, right)
    if compose_arrangements(normalized_left, normalized_right) != compose_arrangements(left, right):
        raise RuntimeError("pair normalization changed the represented transformation")
    return normalized_left, normalized_right, transfer


def _materialize_lazy_factors(
    stored: list[tuple[tuple[int, ...], int]],
    global_twist_bit: int,
) -> list[tuple[int, ...]]:
    return [twist(base) if (tag ^ global_twist_bit) else base for base, tag in stored]


def _triangular_normalize_sequence(
    n: int,
    macro_power: int,
    factors: Iterable[tuple[int, ...]],
) -> tuple[int, tuple[tuple[int, ...], ...], int, int, int]:
    identity = identity_arrangement(n)
    macro = global_macro(n)
    sequence: list[tuple[int, ...]] = []
    pair_calls = 0
    rewrite_steps = 0
    macro_extractions = 0

    for factor in factors:
        if factor == identity:
            continue
        sequence.append(factor)
        index = len(sequence) - 2
        while index >= 0 and index < len(sequence) - 1:
            pair_calls += 1
            normalized_left, normalized_right, transfer = normalize_factor_pair(
                sequence[index], sequence[index + 1]
            )
            sequence[index] = normalized_left
            sequence[index + 1] = normalized_right
            if transfer != identity:
                rewrite_steps += 1
            if sequence[index + 1] == identity:
                sequence.pop(index + 1)
            if index < len(sequence) and sequence[index] == macro:
                for prefix_index in range(index):
                    sequence[prefix_index] = twist(sequence[prefix_index])
                sequence.pop(index)
                macro_power += 1
                macro_extractions += 1
                index = min(index - 1, len(sequence) - 2)
            else:
                index -= 1

    sequence = [factor for factor in sequence if factor != identity]
    for index in range(len(sequence) - 1):
        if prefix_gcd(right_completion(sequence[index]), sequence[index + 1]) != identity:
            raise RuntimeError("factor sequence is not locally greedy")
    if any(factor in (identity, macro) for factor in sequence):
        raise RuntimeError("normal form contains a forbidden trivial or macro factor")
    return macro_power, tuple(sequence), pair_calls, rewrite_steps, macro_extractions


def normalize(
    object_count: int,
    word: Iterable[SignedGenerator | tuple[int, int]],
) -> NormalForm:
    n = int(object_count)
    identity_arrangement(n)
    macro_power = 0
    stored: list[tuple[tuple[int, ...], int]] = []
    global_twist_bit = 0
    generator_count = 0

    for raw in word:
        if isinstance(raw, SignedGenerator):
            index, sign = raw.index, raw.sign
        else:
            index, sign = int(raw[0]), int(raw[1])
        if not 1 <= index < n:
            raise ValueError(f"invalid local index {index} for object_count={n}")
        if sign not in (-1, 1):
            raise ValueError("generator sign must be -1 or +1")
        generator_count += 1
        atom = adjacent_arrangement(n, index)
        if sign == 1:
            stored.append((atom, global_twist_bit))
        else:
            macro_power -= 1
            global_twist_bit ^= 1
            desired = twist(right_completion(atom))
            stored.append((desired, global_twist_bit))

    materialized = _materialize_lazy_factors(stored, global_twist_bit)
    macro_power, factors, pair_calls, rewrite_steps, macro_extractions = _triangular_normalize_sequence(
        n, macro_power, materialized
    )
    pair_call_limit = generator_count * max(0, generator_count - 1) // 2 + generator_count
    if pair_calls > pair_call_limit:
        raise RuntimeError("triangular pair-call bound violated")

    LAST_STATS.clear()
    LAST_STATS.update({
        "object_count": n,
        "generator_count": generator_count,
        "factor_count": len(factors),
        "pair_calls": pair_calls,
        "pair_call_limit": pair_call_limit,
        "rewrite_steps": rewrite_steps,
        "macro_extractions": macro_extractions,
        "full_factor_family_enumerated": False,
        "full_completion_matrix_materialized": False,
        "fixed_N_loop_bounds_used": False,
        "maximum_supported_N_present": False,
        "lazy_prefix_twist_used": True,
        "triangular_pair_schedule_used": True,
    })
    return NormalForm(n, macro_power, factors)


def expand_normal_form(normal_form: NormalForm) -> tuple[SignedGenerator, ...]:
    n = normal_form.object_count
    macro_word = canonical_local_word(global_macro(n))
    output: list[SignedGenerator] = []
    if normal_form.macro_power >= 0:
        for _ in range(normal_form.macro_power):
            output.extend(SignedGenerator(index, 1) for index in macro_word)
    else:
        inverse_macro_word = tuple(reversed(macro_word))
        for _ in range(-normal_form.macro_power):
            output.extend(SignedGenerator(index, -1) for index in inverse_macro_word)
    for factor in normal_form.factors:
        output.extend(SignedGenerator(index, 1) for index in canonical_local_word(factor))
    return tuple(output)


def normal_form_key(normal_form: NormalForm) -> tuple[int, tuple[tuple[int, ...], ...]]:
    return normal_form.macro_power, normal_form.factors


def equivalent_by_normal_form(
    object_count: int,
    left_word: Iterable[SignedGenerator | tuple[int, int]],
    right_word: Iterable[SignedGenerator | tuple[int, int]],
) -> bool:
    return normal_form_key(normalize(object_count, left_word)) == normal_form_key(
        normalize(object_count, right_word)
    )


DISCOVERY_METADATA = {'audit_extract': True}
