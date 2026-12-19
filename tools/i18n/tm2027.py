#!/usr/bin/env python3
"""Pairs the German texts of BMMAIN.EXE with the Italian texts of TM2027.exe.

TM2027 is an Italian rework of Bundesliga Manager Professional 2.0 by TheRuler76 and others
(`docs/i18n/SOURCES.md`). Its executable keeps the code layout of the German one: every far
pointer to a text sits at the same place in both files, so the text a pointer leads to in
the German file and the text the same pointer leads to in the Italian file are one pair.

    python3 tools/i18n/tm2027.py BMMAIN_UNPACKED.EXE TM2027.exe > pairs.tsv

`BMMAIN_UNPACKED.EXE` is the German executable without its EXEPACK shell (`docs/re/GHIDRA.md`).
The output has one line per pointer: where the pointer is, the German text, the Italian text.
Neither executable is part of this repository."""

from __future__ import annotations

import struct
import sys

# The German texts: the ASCII slots that hold the umlauts' glyphs, and code page 437.
GERMAN = {0x5B: "Ä", 0x5C: "Ö", 0x5D: "Ü", 0x7B: "ä", 0x7C: "ö", 0x7D: "ü", 0x7E: "ß",
          0x8E: "Ä", 0x99: "Ö", 0x9A: "Ü", 0x84: "ä", 0x94: "ö", 0x81: "ü", 0xE1: "ß"}
# TM2027 redrew the same slots as the accented letters of Italian.
ITALIAN = {0x2A: "à", 0x7B: "è", 0x5D: "é", 0x5B: "ì", 0x7D: "ò", 0x7C: "ù", 0x7E: "º"}
ACCENTED = "àèéìòù"


def load(path: str) -> tuple[bytes, list[int]]:
    """The load image of an MZ executable and the image offsets of its relocations."""
    data = open(path, "rb").read()
    if data[:2] != b"MZ":
        sys.exit(f"{path}: not an MZ executable")
    count, header = struct.unpack_from("<H", data, 6)[0], struct.unpack_from("<H", data, 8)[0]
    table = struct.unpack_from("<H", data, 24)[0]
    relocs = []
    for i in range(count):
        offset, segment = struct.unpack_from("<HH", data, table + 4 * i)
        relocs.append(segment * 16 + offset)
    return data[header * 16:], sorted(relocs)


def data_segment(image: bytes, relocs: list[int]) -> int:
    """The segment most relocations name: the data segment, where the texts are."""
    seen: dict = {}
    for at in relocs:
        seg = struct.unpack_from("<H", image, at)[0]
        seen[seg] = seen.get(seg, 0) + 1
    return max(seen, key=seen.get)


def text(image: bytes, at: int, table: dict) -> str | None:
    """The NUL-ended text at `at`, or `None` when the bytes there are no text."""
    end = image.find(b"\0", at)
    if at >= len(image) or end < 0:
        return None
    out = []
    for b in image[at:end]:
        if b in table:
            out.append(table[b])
        elif 0x20 <= b < 0x7F:
            out.append(chr(b))
        else:
            return None
    return "".join(out)


def capitals(value: str) -> str:
    """An accented letter beside capitals is a capital: the slot holds one glyph for both."""
    out = list(value)
    for i, ch in enumerate(out):
        if ch not in ACCENTED:
            continue
        before = out[i - 1] if i else ""
        after = out[i + 1] if i + 1 < len(out) else ""
        beside = before if before.isalpha() else after if after.isalpha() else ""
        if beside:
            if beside.isupper():
                out[i] = ch.upper()
        else:
            near = [c for c in value[max(0, i - 6):i + 7] if c.isalpha() and c not in ACCENTED]
            if near and all(c.isupper() for c in near):
                out[i] = ch.upper()
    return "".join(out)


def main() -> int:
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    german, german_relocs = load(sys.argv[1])
    italian, italian_relocs = load(sys.argv[2])
    seg = data_segment(german, german_relocs)
    if data_segment(italian, italian_relocs) != seg:
        sys.exit("the two executables do not share the data segment: not the same build")
    base = seg * 16
    there = set(italian_relocs)
    pairs = 0
    for at in german_relocs:
        if struct.unpack_from("<H", german, at)[0] != seg:
            continue
        if at not in there or struct.unpack_from("<H", italian, at)[0] != seg:
            continue
        de = text(german, base + struct.unpack_from("<H", german, at - 2)[0], GERMAN)
        it = text(italian, base + struct.unpack_from("<H", italian, at - 2)[0], ITALIAN)
        if de is None or it is None:
            continue
        where = f"data:{at - 2 - base:04x}" if at >= base else f"code:{at - 2:05x}"
        print(f"{where}\t{de}\t{capitals(it)}")
        pairs += 1
    print(f"{pairs} pairs", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
