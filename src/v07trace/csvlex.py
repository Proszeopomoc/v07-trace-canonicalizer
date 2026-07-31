from __future__ import annotations

import csv
from dataclasses import dataclass
import io


@dataclass(frozen=True)
class RawRecord:
    body: bytes
    terminator: bytes

    @property
    def raw(self) -> bytes:
        return self.body + self.terminator


def split_csv_records(raw: bytes) -> list[RawRecord]:
    records: list[RawRecord] = []
    start = 0
    i = 0
    quoted = False
    while i < len(raw):
        byte = raw[i]
        if byte == 0x22:
            if quoted and i + 1 < len(raw) and raw[i + 1] == 0x22:
                i += 2
                continue
            quoted = not quoted
            i += 1
            continue
        if not quoted and byte in (0x0A, 0x0D):
            if byte == 0x0D and i + 1 < len(raw) and raw[i + 1] == 0x0A:
                records.append(RawRecord(raw[start:i], b"\r\n"))
                i += 2
            else:
                records.append(RawRecord(raw[start:i], bytes((byte,))))
                i += 1
            start = i
            continue
        i += 1
    if quoted:
        raise ValueError("unterminated quoted CSV field")
    if start < len(raw) or not records:
        records.append(RawRecord(raw[start:], b""))
    return records


def parse_record(record: RawRecord) -> tuple[str, ...]:
    text = record.body.decode("utf-8")
    reader = csv.reader(io.StringIO(text, newline=""))
    rows = list(reader)
    if len(rows) != 1:
        raise ValueError("one raw CSV record did not parse to one logical row")
    return tuple(rows[0])
