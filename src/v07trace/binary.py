from __future__ import annotations


def uvarint(value: int) -> bytes:
    if value < 0:
        raise ValueError("uvarint cannot encode a negative value")
    out = bytearray()
    while value >= 0x80:
        out.append((value & 0x7F) | 0x80)
        value >>= 7
    out.append(value)
    return bytes(out)


def read_uvarint(data: bytes, pos: int) -> tuple[int, int]:
    value = 0
    shift = 0
    while True:
        if pos >= len(data):
            raise ValueError("truncated uvarint")
        byte = data[pos]
        pos += 1
        value |= (byte & 0x7F) << shift
        if not byte & 0x80:
            return value, pos
        shift += 7
        if shift > 4096:
            raise ValueError("uvarint is too long")


def add_blob(out: bytearray, blob: bytes) -> None:
    out += uvarint(len(blob))
    out += blob


def read_blob(data: bytes, pos: int) -> tuple[bytes, int]:
    size, pos = read_uvarint(data, pos)
    end = pos + size
    if end > len(data):
        raise ValueError("truncated blob")
    return data[pos:end], end
