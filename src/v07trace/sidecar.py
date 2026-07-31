from __future__ import annotations

from .binary import add_blob, read_blob, read_uvarint, uvarint
from . import erdos_v07 as algebra


def encode_bigint(value: int) -> bytes:
    return b"" if value == 0 else value.to_bytes((value.bit_length() + 7) // 8, "big")


def decode_bigint(blob: bytes) -> int:
    return int.from_bytes(blob, "big") if blob else 0


def permutation_rank(permutation: tuple[int, ...]) -> int:
    items = list(range(1, len(permutation) + 1))
    rank = 0
    for index, value in enumerate(permutation):
        position = items.index(value)
        rank = rank * (len(permutation) - index) + position
        items.pop(position)
    return rank


def permutation_unrank(size: int, rank: int) -> tuple[int, ...]:
    digits = [0] * size
    for base in range(1, size + 1):
        digits[size - base] = rank % base
        rank //= base
    if rank:
        raise ValueError("permutation rank outside range")
    items = list(range(1, size + 1))
    return tuple(items.pop(digit) for digit in digits)


def arrangement_from_normal_form(normal: algebra.NormalForm) -> tuple[int, ...]:
    current = list(range(1, normal.object_count + 1))
    for generator in algebra.expand_normal_form(normal):
        index = generator.index - 1
        current[index], current[index + 1] = current[index + 1], current[index]
    return tuple(current)


def encode_normal_form(permutation: tuple[int, ...]) -> bytes:
    size = len(permutation)
    if permutation == tuple(range(1, size + 1)):
        return b"I"
    word = algebra.canonical_local_word(permutation)
    normal = algebra.normalize(size, ((index, 1) for index in word))
    if arrangement_from_normal_form(normal) != permutation:
        raise RuntimeError("V07 normal form changed the permutation")
    out = bytearray(b"N")
    out += uvarint(normal.object_count)
    out += uvarint(normal.macro_power * 2 if normal.macro_power >= 0 else -normal.macro_power * 2 - 1)
    out += uvarint(len(normal.factors))
    for factor in normal.factors:
        add_blob(out, encode_bigint(permutation_rank(factor)))
    return bytes(out)


def decode_normal_form(blob: bytes, expected_size: int) -> tuple[int, ...]:
    if blob == b"I":
        return tuple(range(1, expected_size + 1))
    if not blob.startswith(b"N"):
        raise ValueError("bad V07 sidecar entry")
    pos = 1
    size, pos = read_uvarint(blob, pos)
    if size != expected_size:
        raise ValueError("V07 sidecar size mismatch")
    macro_encoded, pos = read_uvarint(blob, pos)
    macro = macro_encoded // 2 if macro_encoded % 2 == 0 else -(macro_encoded // 2) - 1
    factor_count, pos = read_uvarint(blob, pos)
    factors = []
    for _ in range(factor_count):
        rank_blob, pos = read_blob(blob, pos)
        factors.append(permutation_unrank(size, decode_bigint(rank_blob)))
    if pos != len(blob):
        raise ValueError("V07 sidecar trailing bytes")
    return arrangement_from_normal_form(algebra.NormalForm(size, macro, tuple(factors)))
