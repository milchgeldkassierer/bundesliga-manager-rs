"""The game's text bytes and its bitmap fonts, for tools/i18n.py.

Byte texts are code page 437 with the German letters also reachable through the ASCII
slots that hold their glyphs (`docs/re/font.md`). The font metrics are those of the 2x
fonts in `docs/mod2026/fonts`, whose glyphs are exactly twice as wide as the original's,
so a width measured here is the width `Gfx::text_width` returns in the game."""

from __future__ import annotations

import re
import unicodedata
from pathlib import Path

FONT_NAMES = {1: "micro4", 2: "flow", 3: "newbold"}
EURO = 0xD5

# Byte -> character for the texts in the sources.
SLOTS = {0x5B: "Ä", 0x5D: "Ü", 0x7B: "ä", 0x7C: "ö", 0x7D: "ü", 0x7E: "ß"}
CP437 = {0x8E: "Ä", 0x99: "Ö", 0x9A: "Ü", 0x84: "ä", 0x94: "ö", 0x81: "ü", 0xE1: "ß"}
# Character -> byte, in the two spellings of the sources.
TO_SLOT = {v: k for k, v in SLOTS.items()} | {"Ö": 0x99, "€": EURO}
TO_CP437 = {v: k for k, v in CP437.items()} | {"€": EURO}

# The letters other languages need that the port drew glyphs for
# (crates/bmp-formats/data/accent_glyphs.txt), by their byte codes (code page 850).
ACCENTS = {0x85: "à", 0x8A: "è", 0x82: "é", 0x8D: "ì", 0x95: "ò", 0x97: "ù", 0xB7: "À", 0xD4: "È",
           0x90: "É", 0xDE: "Ì", 0xE3: "Ò", 0xEB: "Ù", 0xA6: "ª", 0xA7: "º"}
TO_ACCENT = {v: k for k, v in ACCENTS.items()}

# What a language writes when the fonts have no glyph for an accented letter
# (docs/i18n/PLAN.md, "Glyphs"): Italian puts an apostrophe after the vowel, as Italian
# text without accents traditionally does; the others drop the accent.
APOSTROPHE_LANGS = {"it"}
SPECIAL = {"œ": "oe", "Œ": "OE", "æ": "ae", "Æ": "AE", "«": '"', "»": '"', "¿": "?", "¡": "!",
           "’": "'", "‘": "'", "“": '"', "”": '"', "–": "-", "—": "-", "…": "...", " ": " "}


def decode(value: bytes) -> str | None:
    """The characters of a byte text, or `None` when it holds bytes that are no text."""
    out = []
    for b in value:
        if b in SLOTS:
            out.append(SLOTS[b])
        elif b in CP437:
            out.append(CP437[b])
        elif b == EURO:
            out.append("€")
        elif b in ACCENTS:
            out.append(ACCENTS[b])
        elif 0x20 <= b < 0x7F or b == 10:
            out.append(chr(b))
        else:
            return None
    return "".join(out)


def fallback(ch: str, lang: str) -> str:
    """The characters drawn for `ch`, which the fonts do not have."""
    if ch in SPECIAL:
        return SPECIAL[ch]
    base = unicodedata.normalize("NFD", ch)
    if len(base) > 1 and base[0].isascii():
        return base[0] + ("'" if lang in APOSTROPHE_LANGS else "")
    return "?"


def encode(text: str, lang: str = "de", cp437: bool = False) -> tuple[bytes, list[str]]:
    """The bytes the game draws for `text`, and the characters that needed the fallback."""
    table = TO_CP437 if cp437 else TO_SLOT
    out, missing = bytearray(), []
    for ch in text:
        if ch in table:
            out.append(table[ch])
        elif ch in TO_ACCENT:
            out.append(TO_ACCENT[ch])
        elif ch in "[]{|}~" and not cp437:
            # These ASCII characters cannot be drawn: their slots hold the German letters.
            missing.append(ch)
            out.append(0x20)
        elif " " <= ch <= "~" or ch == "\n":
            out.append(ord(ch))
        else:
            missing.append(ch)
            out += fallback(ch, lang).encode("ascii", "replace")
    return bytes(out), missing


def map_char(c: int) -> int:
    """`font_map_char_to_glyph` (BMMAIN.EXE 45ac:16a0): the glyph slot of a byte."""
    pairs = {0x5C: 0x60, 0x8E: 0x5B, 0x99: 0x5C, 0x9A: 0x5D, 0x84: 0x7B, 0x94: 0x7C, 0x81: 0x7D, 0xE1: 0x7E}
    if c < 0x20:
        c = 0x20
    elif c in pairs:
        c = pairs[c]
    elif c >= 0x7F:
        c = 0x20
    return c - 0x20


class Fonts:
    """Glyph widths and blank glyphs of the three bitmap fonts."""

    def __init__(self, root: Path):
        self.width: dict = {}
        self.blank: dict = {}
        self.height: dict = {}
        for num, name in FONT_NAMES.items():
            glyphs: dict = {}
            cur = None
            for line in (root / "docs/mod2026/fonts" / f"{name}.txt").read_text().split("\n"):
                if line.startswith("glyph "):
                    cur = int(line.split()[1], 16)
                    glyphs[cur] = []
                elif cur is not None and line[:1] in (".", "#"):
                    glyphs[cur].append(line)
            self.width[num] = {c: len(rows[0]) // 2 for c, rows in glyphs.items()}
            self.blank[num] = {c for c, rows in glyphs.items() if not any("#" in r for r in rows)}
            self.height[num] = len(glyphs[0x41]) // 2
        # The letters of other languages are drawn at 1x.
        font, cur = 0, None
        self.accent: dict = {num: {} for num in FONT_NAMES}
        for line in (root / "crates/bmp-formats/data/accent_glyphs.txt").read_text().split("\n"):
            if line.startswith("font "):
                font = {v: k for k, v in FONT_NAMES.items()}[line.split()[1].removesuffix(".font")]
            elif line.startswith("glyph "):
                cur = int(line.split()[1], 16)
            elif cur is not None and line[:1] in (".", "#") and cur not in self.accent[font]:
                self.accent[font][cur] = len(line)

    def px(self, font: int, data: bytes) -> int:
        """`Gfx::text_width` with the mod's euro glyph installed."""
        w = self.width[font]
        a = self.accent[font]
        return sum(w[EURO] if b == EURO else a[b] if b in a else w[0x20 + map_char(b)] for b in data)

    def invisible(self, font: int, data: bytes) -> set:
        """Bytes of `data` other than blanks that the font draws as nothing."""
        return {chr(b) for b in data if b not in (0x20, EURO) and b not in self.accent[font] and 0x20 + map_char(b) in self.blank[font] and b >= 0x21}


def cmap(ttf: Path) -> set:
    """The code points a TrueType font maps to a glyph (cmap formats 4 and 12)."""
    d = ttf.read_bytes()
    u16 = lambda o: int.from_bytes(d[o : o + 2], "big")
    u32 = lambda o: int.from_bytes(d[o : o + 4], "big")
    tables = {d[12 + 16 * k : 16 + 16 * k]: u32(20 + 16 * k) for k in range(u16(4))}
    base = tables[b"cmap"]
    found: set = set()
    for k in range(u16(base + 2)):
        sub = base + u32(base + 8 + 8 * k)
        fmt = u16(sub)
        if fmt == 4:
            segs = u16(sub + 6) // 2
            ends, starts = sub + 14, sub + 16 + 2 * segs
            deltas, offsets = starts + 2 * segs, starts + 4 * segs
            for s in range(segs):
                lo, hi = u16(starts + 2 * s), u16(ends + 2 * s)
                off = u16(offsets + 2 * s)
                for c in range(lo, min(hi, 0xFFFE) + 1):
                    if off == 0:
                        g = (c + u16(deltas + 2 * s)) & 0xFFFF
                    else:
                        g = u16(offsets + 2 * s + off + 2 * (c - lo))
                    if g:
                        found.add(c)
        elif fmt == 12:
            for g in range(u32(sub + 12)):
                o = sub + 16 + 12 * g
                found.update(range(u32(o), u32(o + 4) + 1))
    return found


SLOT_ORIGINAL = re.compile(r"[$#^]")
SLOT_BRACES = re.compile(r"\{[A-Za-z]+\}")
