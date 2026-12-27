#!/usr/bin/env python3
"""The translation tool of the game (docs/i18n/PLAN.md, docs/i18n/TRANSLATING.md).

    tools/i18n.py extract            write translations/de.pot and de.newspaper.pot from the code
    tools/i18n.py extract --check    fail when those files are not what the code gives
    tools/i18n.py update <lang>      bring translations/<lang>.po up to date with the template
    tools/i18n.py check <lang>...    measure a translation against the limits; lists every problem
    tools/i18n.py stats              entries, limits and progress per language file
    tools/i18n.py inventory          the numbers of the plan: texts per crate and module, encodings
    tools/i18n.py glyphs             which characters the bitmap fonts and the HD typeface have
    tools/i18n.py worklist <lang>    untranslated entries, one line each (id, limit, German)
    tools/i18n.py apply <lang> <f>   take translations from lines "id<TAB>text" as drafts

The German texts are literals in the Rust sources: byte strings in the game's own
encoding (`b"VERL{NGERN"`) and, in parts of Mod 2026, UTF-8 strings. `extract` reads every
`.rs` file below `crates/*/src`, leaves out comments and test code and decides by the
rules in `classify` which literals are texts the player sees (`inventory --rejects` lists
what was left out and why). For every text it works out the font and the room the screen
gives it, where the code says so, and writes one entry to the template.

A text is identified by the module it is in and its German wording, as in gettext: the
entry of `b"SAISONENDE"` in `crates/bmp/src/game/office.rs` is `bmp::game::office` +
"SAISONENDE". The short id in each entry's comment is a hash of the two.
"""

from __future__ import annotations

import argparse
import hashlib
import re
import sys
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "i18n"))
import rustscan  # noqa: E402
import textenc  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "translations"
SCREEN_W = 320

# ---------------------------------------------------------------------------------------
# Which literals are texts
# ---------------------------------------------------------------------------------------

# Files whose plain (UTF-8) string literals are texts the game shows.
UTF8_TEXT_FILES = {
    "crates/bmp-game/src/match_report/texts.rs",
    "crates/bmp-game/src/match_report/outcome.rs",
    "crates/bmp-game/src/match_report.rs",
    "crates/bmp/src/hd/office_art.rs",
    "crates/bmp/src/hd/facilities.rs",
    "crates/bmp/src/hd/typeface.rs",
    "crates/bmp/src/hd/charts.rs",
    "crates/bmp/src/hd/press.rs",
    "crates/bmp/src/intro/hd.rs",
}
# Constants of other files that hold UTF-8 texts.
UTF8_TEXT_ITEMS = {
    ("crates/bmp/src/game/start_menu.rs", "LEVEL_LABELS"),
    ("crates/bmp/src/game/start_menu.rs", "MODE_ROWS"),
    ("crates/bmp/src/hd.rs", "new"),
}
# Mod 2026 files whose module doc does not start with the marker.
MOD_PREFIXES = ("crates/bmp-game/src/mod", "crates/bmp/src/hd", "crates/bmp/src/intro/hd.rs", "crates/bmp-game/src/match_report", "crates/bmp/src/moddata.rs")
# The command line and the tools: English, not part of the game's screens.
TOOL_FILES = {"crates/bmp/src/main.rs", "crates/bmp/src/compare.rs", "crates/bmp/src/scene_tool.rs"}
# Crates and files without any text of the game (file formats, sound, the language layer).
NO_TEXT_PREFIXES = ("crates/bmp-formats/", "crates/bmp-sound/", "crates/bmp-i18n/", "crates/bmp/src/audio.rs")
# Literals that look like texts and are none: file magics, settings values, names of files.
NOT_TEXT = {b"BMPMOD26", b"BMPNEWS1", b"MZ", b"Modern", b"Classic", b"PIC", b"BMPLEDG1", b"MOD 2026\x00",
            b"Mod 2026 data directory, written by `bmp mod2026 build`.\n"}
# Constants whose strings are data, not words: the fixture permutations (letters are team
# slots) and the caption the icon sheet generator redraws to check its font.
DATA_ITEMS = {
    ("crates/bmp-game/src/league.rs", "PAIRINGS"),
    ("crates/bmp-game/src/mod2026.rs", "SIEGER"),
    # The languages' own names on the first screen.
    ("crates/bmp/src/lang.rs", "CHOICES"),
    # The ordinal marks of the original's English and French editions.
    ("crates/bmp/src/game/mod.rs", "append_ordinal_suffix"),
    # Invented company names on the HD view's advertising boards; a file name in a test.
    ("crates/bmp/src/hd/facilities.rs", "sponsors"),
    ("crates/bmp/src/intro/hd.rs", "intro_hd_follows_original"),
}
DIAGNOSTIC_MACROS = {
    "eprintln", "println", "print", "eprint", "format", "panic", "assert", "assert_eq", "assert_ne",
    "debug_assert", "debug_assert_eq", "debug_assert_ne", "unreachable", "unimplemented", "todo", "write",
    "writeln", "include_str", "include_bytes", "concat", "env", "cfg", "matches", "compile_error", "format_args",
}
DIAGNOSTIC_CALLS = {
    "expect", "ok_or", "ok_or_else", "map_err", "Err", "join", "with_extension", "ends_with", "starts_with",
    "strip_prefix", "strip_suffix", "contains", "split", "trim_start_matches", "trim_end_matches", "replace",
    "find", "rfind", "from_bytes", "svg", "image", "bytes", "get", "unwrap_or", "with_file_name", "var", "var_os",
    "read_to_string",
}
FILE_NAME = re.compile(rb"^[\w\-*?\\/.%:]*\.(?:MAN|man|VGA|CP|PAL|DAT|CMF|VOC|EXE|PIC|[TV*])$")
STR_FILE_NAME = re.compile(r"[\w\-/]+\.(webp|svg|png|ttf|json|txt|ini|md|DAT|VGA|CP|MAN|PAL)")
LETTERS = re.compile(rb"[A-Za-z{|}~\[\]\x80-\xff][A-Za-z{|}~\[\]\x80-\xff]")
PIXEL_ART = re.compile(rb"[.WAabs]{2,}")
INFO_PANEL_KEY = 0xC8  # office.rs: the authors' panel is stored scrambled (XOR)

SCREENS = {
    "bmp::game::edition": "Start: choice between the original and Mod 2026",
    "bmp::game::start_menu": "Start menu (new game, managers, clubs, level)",
    "bmp::game::office": "Office (main screen, calendar, authors' panel)",
    "bmp::game::squad_screen": "Squad, line-up and tactics",
    "bmp::game::training": "Training and training camp",
    "bmp::game::transfer_screen": "Transfer market",
    "bmp::game::contract": "Player contracts",
    "bmp::game::negotiation": "Negotiations (transfers, sponsors)",
    "bmp::game::stadium": "Stadium (stands, prices, building)",
    "bmp::game::credits": "Bank (loans, credits)",
    "bmp::game::tables": "League tables, fixtures, strengths, opponent info",
    "bmp::game::cup_screens": "Cups (draws, rounds, results)",
    "bmp::game::live_match": "Match day (live match, ticker)",
    "bmp::game::goal_scene": "Goal scenes",
    "bmp::game::newspaper": "Newspaper page",
    "bmp::game::scorers": "Scorers and player statistics",
    "bmp::game::stats_screens": "Statistics (finances, eternal table, history)",
    "bmp::game::league_stats": "League statistics (Mod 2026)",
    "bmp::game::archive_screens": "Archive of the seasons (Mod 2026)",
    "bmp::game::season_end": "End of the season (titles, promotion, high scores)",
    "bmp::game::season_events": "Events during the season (offers, messages)",
    "bmp::game::season": "Season flow",
    "bmp::game::messages": "Messages and inbox",
    "bmp::game::disk": "Disk menu (save, settings)",
    "bmp::game::load_game": "Loading and saving games",
    "bmp::game::fatal": "Error screen",
    "bmp::game::widgets": "Dialog boxes and buttons",
    "bmp::game": "Game (shared texts)",
    "bmp::teamed": "Team editor",
    "bmp::teamed::club": "Team editor: club page",
    "bmp::teamed::crest_import": "Team editor: crest import",
    "bmp::teamed::save": "Team editor: saving",
    "bmp::teamed::uefa": "Team editor: European clubs",
    "bmp::teamed::dialog": "Team editor: dialogs",
    "bmp::hd": "HD view",
    "bmp::hd::office_art": "HD view: labels painted into the office icons",
    "bmp::hd::facilities": "HD view: labels painted into menu sheets and the stadium",
    "bmp::hd::typeface": "HD view: labels painted into pictures",
    "bmp::intro::hd": "HD view: title",
    "bmp_game::match_report::texts": "Newspaper: match report sentences and headlines (Mod 2026)",
    "bmp_game::match_report": "Newspaper: words the match report puts into its sentences (Mod 2026)",
    "bmp_game::match_report::outcome": "Newspaper: season outcome headlines (Mod 2026)",
    "bmp_game::news::templates": "News and newspaper of the original",
    "bmp_game::news": "News of the original",
    "bmp_game::mod_mail": "Mails (Mod 2026)",
    "bmp_game::mod2026": "Captions drawn into the icon sheet, currency (Mod 2026)",
    "bmp_game::sponsors": "Sponsor offers (Mod 2026)",
    "bmp_game::finance": "Finance texts",
    "bmp_game::season": "Season messages",
    "bmp_game::league": "League texts",
    "bmp_game::stats": "Statistics texts",
}

# Fonts are numbered as the graphics library does (`gfx::FONT_NAMES`): 1 micro4, 2 flow,
# 3 newbold. The game's `set_font(n)` counts differently (`host::GAME_FONT_TO_LIBRARY`:
# 1 flow, 2 micro4, 3 newbold), and so does the team editor's (1 newbold, 2 flow, 3 micro4).
GAME_FONT_TO_LIBRARY = [0, 2, 1, 3]
TEAMED_FONT_TO_LIBRARY = [0, 3, 2, 1]


def library_font(path: str, n: int) -> int:
    table = TEAMED_FONT_TO_LIBRARY if "/teamed/" in path else GAME_FONT_TO_LIBRARY
    return table[n] if 0 < n < 4 else 0


# The text drawing helpers: (indexes of the text arguments, font or None for the current
# one, room in pixels or None, what it is). `box` names the two x arguments of a centred
# text, `x` the left edge of a left-aligned one.
HELPERS = {
    "centered": [dict(text=[1], box=(2, 3))],
    "ui_draw_text_centered_shadow": [dict(text=[2], box=(3, 4))],
    "text_at": [dict(text=[1], x=2)],
    "ui_draw_text_at": [dict(text=[2], x=3)],
    "ui_dialog_box": [dict(text=[1, 2], font=2, px=0x12F - 0xB9, what="line of the two-line message box (top right)")],
    "dialog_okay": [dict(text=[1, 2, 3, 4], font=2, px=0xF5 - 0x3C, what="line of the four-line message box")],
    "dialog_okay_auto": [dict(text=[2, 3, 4, 5], font=2, px=0xF5 - 0x3C, what="line of the four-line message box")],
    "dialog_two_choice": [
        dict(text=[2], font=2, px=0xE6 - 0x4F, what="title of a question box"),
        dict(text=[3, 4, 5], font=1, px=0xE6 - 0x4F, what="line of a question box"),
        dict(text=[6, 7], font=1, px=0x39 - 1, what="button of a question box (57x12)"),
    ],
    "register": [dict(text=[3], font=1, px=0x39 - 1, what="text button (57x12)")],
    # The team editor's two message boxes (`teamed::dialog`, `teamed::uefa`).
    "message": [dict(text=[2, 3], font=1, px=0x77 - 1, what="line of the team editor's message box")],
}
HELPERS["dialog_two_choice_on"] = HELPERS["dialog_two_choice"]


def classify(lit: rustscan.Literal, slot_names: set) -> None:
    v = lit.value
    name = lit.enclosing()
    macro = name.rstrip("!")
    if lit.in_test:
        lit.reject = "test code"
    elif lit.path.startswith(NO_TEXT_PREFIXES):
        lit.reject = "file formats, sound, language layer"
    elif lit.path in TOOL_FILES:
        lit.reject = "command line and tools (English)"
    elif name.endswith("!") and macro in DIAGNOSTIC_MACROS:
        lit.reject = "diagnostic or code"
    elif v in NOT_TEXT:
        lit.reject = "magic number, setting or file name"
    elif (lit.path, lit.item) in DATA_ITEMS:
        lit.reject = "data in letters"
    elif lit.kind == "bytes":
        if macro == "from_bytes":
            lit.reject = "diagnostic or code"
        elif not LETTERS.search(v) and not re.search(r"\b(ctx=|forms\b)", lit.note):
            lit.reject = "no word"
        elif FILE_NAME.match(v):
            lit.reject = "magic number, setting or file name"
        elif PIXEL_ART.fullmatch(v):
            lit.reject = "pixel art"
        elif lit.path.endswith("game/office.rs") and any(b >= 0x80 for b in v) and textenc.decode(bytes(b ^ INFO_PANEL_KEY for b in v)):
            lit.value = bytes(b ^ INFO_PANEL_KEY for b in v)
            lit.tags.add("scrambled")
        elif textenc.decode(v) is None:
            lit.reject = "binary data"
    else:
        text = v.decode("utf-8", "replace")
        german = any(ch in text for ch in "äöüßÄÖÜ")
        listed = lit.path in UTF8_TEXT_FILES or (lit.path, lit.item) in UTF8_TEXT_ITEMS
        if not name.endswith("!") and macro in DIAGNOSTIC_CALLS:
            lit.reject = "diagnostic or code"
        elif not listed and not german:
            lit.reject = "UTF-8 literal outside the text files"
        elif not re.search(r"[A-Za-zÄÖÜäöüß]{2}", text):
            lit.reject = "no word"
        elif STR_FILE_NAME.fullmatch(text):
            lit.reject = "magic number, setting or file name"
        elif lit.path.endswith("match_report.rs") and text.lower() in slot_names:
            lit.reject = "name of a slot"
        elif re.fullmatch(r"[a-z][a-z0-9_\-]*", text) and "match_report" not in lit.path:
            lit.reject = "identifier"
    if lit.reject:
        return
    tags = lit.tags
    if lit.kind == "bytes":
        raw = v
        if any(b in b"[]{|}~" for b in raw):
            tags.add("enc:game-slots")
        if any(b in textenc.CP437 for b in raw):
            tags.add("enc:cp437")
        if textenc.EURO in raw:
            tags.add("enc:euro")
        if not any(b >= 0x80 or b in b"[]{|}~" for b in raw):
            tags.add("enc:ascii")
        if b"$" in v or b"^" in v or (b"#" in v and "news" in lit.path):
            tags.add("tpl:original")
        if v != v.strip(b" ") or (v.endswith((b":", b"=")) and len(v) > 1):
            tags.add("fragment")
        if re.search(rb"\S {2,}\S", v):
            tags.add("columns")
    else:
        text = v.decode("utf-8", "replace")
        tags.add("enc:utf8")
        if textenc.SLOT_BRACES.search(text):
            tags.add("tpl:braces")
        if text != text.strip(" "):
            tags.add("fragment")
    if lit.path.startswith("crates/bmp/src/hd") or lit.path == "crates/bmp/src/intro/hd.rs":
        tags.add("picture:hd")
    if lit.path == "crates/bmp-game/src/mod2026.rs" and lit.item not in ("currency",):
        tags.add("picture:icons")


def module_of(path: str) -> str:
    crate, _, rest = path.replace("crates/", "").partition("/src/")
    parts = [crate.replace("-", "_")] + rest[:-3].split("/")
    if parts[-1] in ("mod", "lib", "main"):
        parts.pop()
    return "::".join(parts)


# ---------------------------------------------------------------------------------------
# Extraction: texts, fonts, limits
# ---------------------------------------------------------------------------------------


@dataclass
class Entry:
    ctxt: str
    msgid: str
    kind: str
    cp437: bool = False
    refs: list = field(default_factory=list)
    items: list = field(default_factory=list)
    docs: list = field(default_factory=list)
    uses: list = field(default_factory=list)
    tags: set = field(default_factory=set)
    mod: bool = False
    font: int = 0  # 0: no bitmap font (HD typeface or a picture)
    font_known: bool = False
    fonts: set = field(default_factory=set)  # every font a place of the text was seen in
    boxes: list = field(default_factory=list)  # (px, description): measured room
    edges: list = field(default_factory=list)  # px to the screen edge
    group_px: int = 0
    group_chars: int = 0
    domain: str = "game"

    @property
    def id(self) -> str:
        return hashlib.sha1((self.ctxt + "\x04" + self.msgid).encode()).hexdigest()[:8]


def load_sources() -> tuple[list, rustscan.Consts]:
    sources, consts = [], rustscan.Consts()
    for path in sorted(ROOT.glob("crates/*/src/**/*.rs")):
        rel = path.relative_to(ROOT).as_posix()
        text = path.read_text(encoding="utf-8")
        sources.append(rustscan.scan(rel, text, MOD_PREFIXES))
        consts.add_source(rel, text)
    slot_names = set()
    for s in sources:
        if s.path.endswith("match_report/texts.rs"):
            slot_names = {m[1:-1].lower() for m in textenc.SLOT_BRACES.findall(s.text)}
    for s in sources:
        for lit in s.literals:
            classify(lit, slot_names)
    return sources, consts


CALLERS: dict = {}  # fn name -> [(source, offset)] of its calls, filled by `extract`
LEAVES: dict = {}  # (crate, fn name) -> the font the function leaves selected, 0 when unclear


def note_fonts_left(sources: list) -> None:
    """A helper that selects a font and returns (`frame` draws its title and selects the
    page's font) changes the font of what its caller draws next."""
    LEAVES.clear()
    for s in sources:
        crate = s.path.split("/")[1]
        for f in s.fns:
            if f.test:
                continue
            last = [num for at, num in s.fonts if f.start <= at <= f.end]
            if last:
                font = library_font(s.path, last[-1])
                key = (crate, f.name)
                LEAVES[key] = font if LEAVES.get(key, font) == font else 0



def font_at(src: rustscan.Source, offset: int, depth: int = 0) -> int:
    """The font `set_font` selected last before `offset` in the same function; when the
    function has not selected one yet, the font at the places that call it."""
    fn = None
    for f in src.fns:
        if f.start <= offset <= f.end and (fn is None or f.start > fn.start):
            fn = f
    if fn is None:
        return 0
    best, best_at = 0, -1
    for at, num in src.fonts:
        if fn.start <= at < offset:
            best, best_at = library_font(src.path, num), at
    crate = src.path.split("/")[1]
    for call in src.calls:
        left = LEAVES.get((crate, call.name), 0)
        if left and best_at < call.start < offset and fn.start <= call.start and call.name != fn.name:
            best, best_at = left, call.start
    if not best and depth < 3:
        crate = src.path.split("/")[1]
        seen = Counter(
            font_at(s, at, depth + 1)
            for s, at in CALLERS.get(fn.name, ())
            if s.path.split("/")[1] == crate and not (s is src and fn.start <= at <= fn.end)
        )
        seen.pop(0, None)
        if seen:
            best = seen.most_common(1)[0][0]
    return best


def wrappers(sources: list, consts) -> dict:
    """Functions that hand a parameter on to a drawing helper (`frame(host, title)` centres
    its title in the panel's head, `okay(host, auto, lines)` shows four lines in a message
    box) are helpers themselves: the texts of their calls get the font and the box."""
    found: dict = {}
    clash = set()
    for s in sources:
        defs = [c for c in s.calls if re.search(r"\bfn\s+$", s.text[max(0, c.start - len(c.name) - 8) : c.start - len(c.name)])]
        for d in defs:
            body = next((f for f in s.fns if f.name == d.name and d.end < f.start and not s.text[d.end + 1 : f.start].count(";")), None)
            if body is None or body.test or d.name in HELPERS:
                continue
            params = [s.text[a:b].split(":")[0].strip().removeprefix("mut ").strip() for a, b in rustscan.split_args(s.text, d.start, d.end)]
            # `let [a, b, c, d] = lines;` names the texts of an array parameter.
            alias = {}
            for m in re.finditer(r"\blet\s+\[([a-z0-9_,\s]+)\]\s*=\s*([a-z_][a-z0-9_]*)\s*;", s.text[body.start : body.end]):
                for name in m.group(1).split(","):
                    alias[name.strip()] = m.group(2)
            parts = []
            for call in s.calls:
                base = HELPERS.get(call.name)
                if not base or not (body.start < call.start < body.end):
                    continue
                args = rustscan.split_args(s.text, call.start, call.end)
                for part in base:
                    for k in part["text"]:
                        if k >= len(args):
                            continue
                        arg = s.text[slice(*args[k])].strip().lstrip("&")
                        arg = alias.get(arg, arg)
                        if arg not in params:
                            continue
                        font = part.get("font") or font_at(s, call.start)
                        px, what = part.get("px"), part.get("what", "")
                        if "box" in part and max(part["box"]) < len(args):
                            va, vb = (consts.eval(s.path, s.text[slice(*args[i])].strip()) for i in part["box"])
                            if va is not None and vb is not None:
                                px, what = vb - va, f"centred between x={va} and x={vb}"
                        new = dict(text=[params.index(arg)], font=font, px=px, what=(what + f" (through `{d.name}`)").strip())
                        if new not in parts:
                            parts.append(new)
            if parts and all(p["font"] for p in parts):
                if d.name in found and found[d.name] != parts:
                    clash.add(d.name)
                found[d.name] = parts
    return {name: parts for name, parts in found.items() if name not in clash}


def parse_note(note: str) -> dict:
    out = {}
    for m in re.finditer(r'(\w+)=("[^"]*"|\S+)', note):
        out[m.group(1)] = m.group(2).strip('"')
    if re.search(r"\bfree\b", note):
        out["free"] = "1"
    return out


def extract() -> tuple[list, list]:
    """All sources, and the entries of the template in the order of the code."""
    sources, consts = load_sources()
    fonts = textenc.Fonts(ROOT)
    texts = {id(l): l for s in sources for l in s.literals if not l.reject}
    # Text constants by name, to follow `centered(host, HINT, ...)` to the literal.
    named: dict = defaultdict(list)
    for s in sources:
        for l in s.literals:
            if not l.reject and l.item_kind == "const":
                named[(s.path, l.item)].append(l)
    by_name: dict = defaultdict(set)
    for path, name in named:
        by_name[name].add(path)

    def const_texts(path: str, name: str) -> list:
        if (path, name) in named:
            return named[(path, name)]
        homes = [p for p in by_name.get(name, ()) if p.split("/")[1] == path.split("/")[1]]
        return named[(homes[0], name)] if len(homes) == 1 else []

    CALLERS.clear()
    note_fonts_left(sources)
    fn_names = {f.name for s in sources for f in s.fns}
    for s in sources:
        for call in s.calls:
            if call.name in fn_names and not any(f.test for f in _chain(call)):
                CALLERS.setdefault(call.name, []).append((s, call.start))
    helpers = dict(HELPERS)
    helpers.update(wrappers(sources, consts))
    slot: dict = defaultdict(list)  # id(literal) -> [(font, px or None, edge or None, what)]
    font_seen: dict = {}
    for s in sources:
        lits = [l for l in s.literals if not l.reject]
        # `let [l1, l2, yes, no] = FILE_EXISTS;` names the texts of a constant one by one.
        unpacked = [
            (m.start(), [x.strip() for x in m.group(1).split(",")], m.group(2))
            for m in re.finditer(r"\blet\s+\[([a-z0-9_,\s]+)\]\s*=\s*([A-Z][A-Z0-9_]+)\s*;", s.text)
        ]

        def unpacked_text(name: str, at: int) -> list:
            start = max((f.start for f in s.fns if f.start <= at <= f.end), default=0)
            for pos, names, const in reversed(unpacked):
                if start <= pos < at and name in names:
                    ls = const_texts(s.path, const)
                    return [ls[names.index(name)]] if len(ls) == len(names) else []
            return []

        def bound_text(name: str, at: int) -> tuple[list, bool]:
            """The texts a local name stands for, and whether it is only the start of a line:
            `let line2 = if dfb { ASK_LINE2_DFB } else { ASK_LINE2_EURO };` is one of two
            texts, `let mut l1 = b"Nicht weniger als ".to_vec();` the start of a joined one."""
            start = max((f.start for f in s.fns if f.start <= at <= f.end), default=0)
            found = None
            for m in re.finditer(r"\blet\s+(mut\s+)?" + re.escape(name) + r"\b[^=;]*=\s*", s.text[start:at]):
                found = (start + m.end(), bool(m.group(1)))
            if not found:
                return [], False
            end = s.text.find(";", found[0])
            init = s.text[found[0] : end]
            hit = [l for l in lits if found[0] <= l.start and l.end <= end]
            for m in re.finditer(r"\b([A-Z][A-Z0-9_]{2,})\b((?:\[[^\]]*\])*\.[a-z_]+\b(?!\())?(?!\s*(?:\(|::))", init):
                if not m.group(2):
                    hit += const_texts(s.path, m.group(1))
            return hit, found[1] or ".to_vec()" in init or "cat(" in init

        for call in s.calls:
            parts = helpers.get(call.name)
            if not parts or any(f.test for f in _chain(call)):
                continue
            if re.search(r"\bfn\s+$", s.text[max(0, call.start - len(call.name) - 8) : call.start - len(call.name)]):
                continue
            args = rustscan.split_args(s.text, call.start, call.end)
            for part in parts:
                font = part.get("font") or font_at(s, call.start)
                px, edge, what = part.get("px"), None, part.get("what", "")
                if "box" in part and max(part["box"]) < len(args):
                    a, b = (s.text[x:y].strip() for x, y in (args[part["box"][0]], args[part["box"][1]]))
                    va, vb = consts.eval(s.path, a), consts.eval(s.path, b)
                    if va is not None and vb is not None:
                        px, what = vb - va, f"centred between x={va} and x={vb}"
                    elif b.startswith(a + " +") and (d := consts.eval(s.path, b[len(a) + 2 :])) is not None:
                        px, what = d, f"centred in a box {d} px wide"
                    else:
                        what = "centred text"
                if "x" in part and part["x"] < len(args):
                    x = consts.eval(s.path, s.text[slice(*args[part["x"]])].strip())
                    if x is not None and 0 <= x < SCREEN_W:
                        edge = SCREEN_W - x
                    what = "left-aligned text"
                for k in part["text"]:
                    if k >= len(args):
                        continue
                    a, b = args[k]
                    hit = [l for l in lits if a <= l.start and l.end <= b]
                    part_px, part_what = px, what
                    if not hit and re.fullmatch(r"&?[a-z_][a-z0-9_]*", s.text[a:b].strip()):
                        hit = unpacked_text(s.text[a:b].strip().lstrip("&"), call.start)
                        if not hit:
                            # The start of a line that is joined: the font is known, the room
                            # of the piece is not.
                            hit, joined = bound_text(s.text[a:b].strip().lstrip("&"), call.start)
                            if hit and joined:
                                part_px, part_what = None, "start of a " + what if what else what
                    if not hit:
                        # A field of a table (`TILES[t].name`) names one text of several: which
                        # one is not known here, so such a text needs an `// i18n:` note.
                        for m in re.finditer(r"\b([A-Z][A-Z0-9_]{2,})\b((?:\[[^\]]*\])*\.[a-z_]+\b(?!\())?", s.text[a:b]):
                            if not m.group(2):
                                hit += const_texts(s.path, m.group(1))
                    for l in hit:
                        slot[id(l)].append((font, part_px, edge, part_what))
        # The font at the places a text constant is named.
        for (path, name), ls in named.items():
            if path.split("/")[1] != s.path.split("/")[1] and len(by_name[name]) != 1:
                continue
            for m in re.finditer(r"\b" + name + r"\b", s.text):
                f = font_at(s, m.start())
                if f and (path == s.path or len(by_name[name]) == 1):
                    for l in ls:
                        font_seen.setdefault(id(l), f)

    entries: dict = {}
    order: list = []
    group_of: dict = {}
    by_src = {s.path: s for s in sources}
    for s in sources:
        for l in s.literals:
            if l.reject:
                continue
            if l.kind == "bytes":
                msgid = textenc.decode(l.value)
            else:
                msgid = l.value.decode("utf-8")
            note = parse_note(l.note)
            # The same German text with two uses in one module: `// i18n: ctx=<name>` here
            # and `text!("<name>", ...)` where it is drawn make them two entries.
            ctxt = module_of(l.path) + ("|" + note["ctx"] if "ctx" in note else "")
            key = (ctxt, msgid)
            e = entries.get(key)
            if e is None:
                e = entries[key] = Entry(ctxt, msgid, l.kind)
                order.append(e)
            e.refs.append(f"{l.path}:{l.line}")
            label = f"{l.item_kind} {l.item}" if l.item else ""
            pool = next((f.name for f in reversed(l.frames) if f.char == "[" and f.name and "::texts" in ctxt), "")
            if pool:
                label = f"pool {pool}"
            if label and label not in e.items:
                e.items.append(label)
            doc = _clean_doc(l.doc, l.item_kind == "fn")
            if doc and doc not in e.docs:
                e.docs.append(doc)
            e.tags |= l.tags
            e.mod = e.mod or l.mod
            e.cp437 = e.cp437 or "enc:cp437" in l.tags
            if ctxt.startswith("bmp_game::match_report"):
                e.domain = "newspaper"
            if "note" in note and note["note"] not in e.docs:
                e.docs.insert(0, note["note"])
            if "free" in note:
                e.tags.add("free")
            if re.search(r"\bforms\b", l.note):
                e.tags.add("forms")
            font = {v: k for k, v in textenc.FONT_NAMES.items()}.get(note.get("font", ""), 0)
            for f, px, edge, what in slot.get(id(l), ()):
                font = font or f
                if px is not None:
                    e.boxes.append((px, what))
                if edge is not None:
                    e.edges.append(edge)
                if what and what not in e.uses:
                    e.uses.append(what)
            if "box" in note:
                e.boxes.append((int(note["box"], 0), "set in the code beside the text"))
            font = font or (font_at(s, l.start) if l.item_kind == "fn" else 0) or font_seen.get(id(l), 0)
            if l.kind == "bytes" and "picture:icons" not in l.tags:
                if font:
                    e.fonts.add(font)
                if font and not e.font_known:
                    e.font, e.font_known = font, True
                elif not e.font:
                    e.font = 2
            # Texts of one list or one `match` share the room of the longest of them.
            g = _group(l)
            if g is not None:
                group_of.setdefault((l.path, g), []).append(e)
    for members in group_of.values():
        for font in {m.font for m in members}:
            same = [m for m in members if m.font == font]
            widest = max(_px(fonts, m) for m in same)
            longest = max(_chars(m.msgid) for m in same)
            for m in same:
                m.group_px, m.group_chars = max(m.group_px, widest), max(m.group_chars, longest)
    return sources, order


def _chain(frame):
    while frame is not None:
        yield frame
        frame = frame.parent


def _group(l: rustscan.Literal):
    for f in reversed(l.frames):
        if f.char == "[":
            return f.start
        if f.char == "(" and not f.name:
            continue
        if f.char == "{" and f.is_match:
            return f.start
        return None
    return None


def _clean_doc(doc: str, first_sentence: bool = False) -> str:
    doc = re.sub(r"Origin: (BMMAIN|TEAMED)\.EXE.*$", "", doc)
    if first_sentence:
        doc = re.split(r"(?<=[a-z)])[.:] ", doc, maxsplit=1)[0]
    doc = re.sub(r"\[`?([^\]`]+)`?\](\([^)]*\))?", r"\1", doc).replace("`", "")
    doc = re.sub(r"\s+", " ", doc).strip()
    return doc if len(doc) <= 220 else doc[:217].rsplit(" ", 1)[0] + " ..."


def _lines(text: str) -> list[str]:
    return re.split(r"[\^\n]", text)


def _chars(text: str) -> int:
    return max(len(l) for l in _lines(text))


def _px(fonts: textenc.Fonts, e: Entry, text: str | None = None, lang: str = "de") -> int:
    """Width of the widest line of the entry's text (or of a translation of it)."""
    if not e.font:
        return 0
    text = e.msgid if text is None else text
    return max(fonts.px(e.font, textenc.encode(l, lang, e.cp437)[0]) for l in _lines(text))


@dataclass
class Limit:
    kind: str  # "measured", "derived" or "free"
    px: int = 0
    chars: int = 0
    font: int = 0
    why: str = ""
    edge: int = 0  # px to the screen edge, 0 when unknown


def limit_of(fonts: textenc.Fonts, e: Entry) -> Limit:
    own_px, own_chars = _px(fonts, e), _chars(e.msgid)
    if e.ctxt == "bmp_game::match_report::texts" or "free" in e.tags:
        return Limit("free", chars=own_chars, why="running text, the game wraps it")
    if not e.font:
        where = "drawn into a picture" if e.tags & {"picture:hd", "picture:icons"} else "no bitmap font"
        return Limit("derived", chars=max(own_chars, e.group_chars), why=f"length of the longest German text in this place; {where}")
    edge = min(e.edges) if e.edges else 0
    if e.boxes:
        px, what = min(e.boxes)
        # A German text wider than the room the code names shows that the room is no limit
        # (the original lets some lines run over their box).
        if px >= own_px:
            return Limit("measured", px, _about(px, own_px, own_chars), e.font, what, edge)
    px = max(own_px, e.group_px)
    why = "width of the widest German text of this list" if e.group_px > own_px else "width of the German text"
    if "fragment" in e.tags:
        why += "; joined with other text on the same line"
    if not e.font_known:
        why += "; font assumed"
    return Limit("derived", px, _about(px, own_px, own_chars), e.font, why, edge)


def _about(px: int, own_px: int, own_chars: int) -> int:
    per = own_px / own_chars if own_px and own_chars else 6
    return max(own_chars if px >= own_px else 0, int(px / per))


# ---------------------------------------------------------------------------------------
# PO files
# ---------------------------------------------------------------------------------------


def po_quote(text: str) -> str:
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t") + '"'


def po_unquote(text: str) -> str:
    out, i = [], 0
    while i < len(text):
        if text[i] == "\\" and i + 1 < len(text):
            out.append({"n": "\n", "t": "\t"}.get(text[i + 1], text[i + 1]))
            i += 2
        else:
            out.append(text[i])
            i += 1
    return "".join(out)


@dataclass
class PoEntry:
    ctxt: str = ""
    msgid: str = ""
    msgstr: str = ""
    comments: list = field(default_factory=list)  # "#." lines without the prefix
    remarks: list = field(default_factory=list)  # "# " lines: the translator's own comments
    refs: list = field(default_factory=list)
    flags: list = field(default_factory=list)
    obsolete: bool = False

    @property
    def id(self) -> str:
        return hashlib.sha1((self.ctxt + "\x04" + self.msgid).encode()).hexdigest()[:8]

    @property
    def fuzzy(self) -> bool:
        return "fuzzy" in self.flags

    def field_of(self, name: str) -> str:
        for c in self.comments:
            if c.startswith(name + ":"):
                return c[len(name) + 1 :].strip()
        return ""

    def limit(self) -> Limit:
        parts = [p.strip() for p in self.field_of("max").split("|")]
        if not parts or parts[0] in ("", "free"):
            return Limit("free")
        lim = Limit("derived")
        for p in parts:
            if m := re.fullmatch(r"(\d+) px", p):
                lim.px = int(m.group(1))
            elif m := re.fullmatch(r"(?:about )?(\d+) characters", p):
                lim.chars = int(m.group(1))
            elif m := re.fullmatch(r"font (\w+)", p):
                lim.font = {v: k for k, v in textenc.FONT_NAMES.items()}[m.group(1)]
            elif m := re.fullmatch(r"screen edge at (\d+) px", p):
                lim.edge = int(m.group(1))
            elif p.startswith(("measured", "derived")):
                lim.kind, _, lim.why = p.partition(": ")
        return lim


HEADER_FIELDS: dict = {}  # language code -> the header lines a language file adds ("X-...: ...")


def po_read(path: Path) -> tuple[list[str], list[PoEntry]]:
    """The header comment lines and the entries of a PO file (the header entry left out)."""
    head: list[str] = []
    entries: list[PoEntry] = []
    cur = PoEntry()
    target = None
    seen_entry = False

    def flush():
        nonlocal cur, target
        if cur.msgid or cur.msgstr or cur.ctxt:
            if cur.msgid == "" and not cur.ctxt:
                # The header entry: the fields a language sets for itself are kept.
                fields = [f for f in cur.msgstr.split("\n") if f]
                code = next((f.split(":", 1)[1].strip() for f in fields if f.startswith("Language:")), "")
                HEADER_FIELDS[code] = [f for f in fields if f.startswith("X-") and not f.startswith("X-Source-Language")]
            else:
                entries.append(cur)
        cur, target = PoEntry(), None

    for raw in path.read_text(encoding="utf-8").split("\n"):
        line = raw.strip()
        obsolete = line.startswith("#~")
        if obsolete:
            line = line[2:].strip()
            cur.obsolete = True
        if not line:
            flush()
            seen_entry = True
        elif line.startswith("#."):
            cur.comments.append(line[2:].strip())
        elif line.startswith("#:"):
            cur.refs += line[2:].split()
        elif line.startswith("#,"):
            cur.flags += [f.strip() for f in line[2:].split(",") if f.strip()]
        elif line.startswith("#"):
            if not seen_entry and not cur.msgid:
                head.append(raw)
            else:
                cur.remarks.append(line)
        elif line.startswith('"'):
            if target:
                setattr(cur, target, getattr(cur, target) + po_unquote(line[1:-1]))
        else:
            for kw, attr in (("msgctxt", "ctxt"), ("msgid", "msgid"), ("msgstr", "msgstr")):
                if line.startswith(kw + " "):
                    target = attr
                    setattr(cur, attr, po_unquote(line[len(kw) + 1 :].strip()[1:-1]))
    flush()
    return head, entries


def po_text(head: list[str], lang: str, entries: list[PoEntry]) -> str:
    out = list(head)
    out += ['msgid ""', 'msgstr ""', '"Project-Id-Version: bmp\\n"', f'"Language: {lang}\\n"', '"MIME-Version: 1.0\\n"',
            '"Content-Type: text/plain; charset=UTF-8\\n"', '"Content-Transfer-Encoding: 8bit\\n"', '"X-Source-Language: de\\n"']
    out += [f'"{f}\\n"' for f in HEADER_FIELDS.get(lang, [])] + [""]
    for e in entries:
        pre = "#~ " if e.obsolete else ""
        out += e.remarks
        if not e.obsolete:
            out += [f"#. {c}" for c in e.comments]
            out += [f"#: {r}" for r in e.refs[:4]]
            if len(e.refs) > 4:
                out.append(f"#. ... and {len(e.refs) - 4} more places")
        if e.flags:
            out.append("#, " + ", ".join(e.flags))
        out += [f"{pre}msgctxt {po_quote(e.ctxt)}", f"{pre}msgid {po_quote(e.msgid)}", f"{pre}msgstr {po_quote(e.msgstr)}", ""]
    return "\n".join(out)


def po_write(path: Path, head: list[str], lang: str, entries: list[PoEntry]) -> None:
    path.write_text(po_text(head, lang, entries), encoding="utf-8")


TEMPLATE_HEAD = """# German source texts of Bundesliga Manager Professional (Rust port) and Mod 2026{what}.
# GENERATED by `tools/i18n.py extract` from the code. Do not edit: change the code and extract again.
# How to translate: docs/i18n/TRANSLATING.md. The plan behind it: docs/i18n/PLAN.md.
#"""
NEWSPAPER_HEAD = """
# NOT READY FOR TRANSLATION: these sentences are filled with German words in German cases
# (docs/i18n/PLAN.md, "Texts with grammar"). They are listed so their size is known."""


def slots_note(e: Entry) -> str:
    notes = []
    if "tpl:original" in e.tags:
        notes.append("$ = a name, # = a number, ^ = line break; keep them all, in this order")
    if "tpl:braces" in e.tags:
        found = sorted(set(textenc.SLOT_BRACES.findall(e.msgid)))
        notes.append(" ".join(found) + " are replaced by the game; keep them as they are")
    elif "^" in e.msgid and "tpl:original" not in e.tags:
        notes.append("^ = line break")
    return "; ".join(notes)


def template_entry(fonts: textenc.Fonts, e: Entry) -> PoEntry:
    lim = limit_of(fonts, e)
    screen = SCREENS.get(e.ctxt.split("|")[0], e.ctxt)
    where = [f"id: {e.id}", "Mod 2026" if e.mod else "original game", screen]
    comments = [" · ".join(where)]
    use = []
    if e.items:
        use.append(", ".join(e.items[:3]))
    use += e.uses[:2]
    if "columns" in e.tags:
        use.append("table head: the columns are placed by the blanks, keep every column where it is")
    if "fragment" in e.tags:
        use.append("part of a line: keep the blanks at its start and end")
    if "scrambled" in e.tags:
        use.append("authors' panel (stored scrambled in the program)")
    if "picture:icons" in e.tags:
        use.append("caption drawn into the icon sheet by the mod's data generator")
    if "picture:hd" in e.tags:
        use.append("label painted into HD artwork")
    if len(e.fonts) > 1:
        other = ", ".join(textenc.FONT_NAMES[f] for f in sorted(e.fonts - {e.font}))
        use.append(f"also drawn in font {other}, where it must fit as well")
    if use:
        comments.append("use: " + "; ".join(use))
    if e.docs:
        comments.append("note: " + e.docs[0])
    if s := slots_note(e):
        comments.append("slots: " + s)
    if "forms" in e.tags:
        comments.append("forms: follows a number; write singular|plural, e.g. \" ANNO| ANNI\", or one form for both")
    own_px, own_chars = _px(fonts, e), _chars(e.msgid)
    if lim.kind == "free":
        comments.append(f"max: free | {lim.why}")
        comments.append(f"German: {len(e.msgid)} characters")
    elif not lim.font:
        comments.append(f"max: {lim.chars} characters | derived: {lim.why}")
        comments.append(f"German: {own_chars} characters")
    else:
        parts = [f"{lim.px} px", f"about {lim.chars} characters", f"font {textenc.FONT_NAMES[lim.font]}", f"{lim.kind}: {lim.why}"]
        if lim.edge and lim.kind != "measured":
            parts.append(f"screen edge at {lim.edge} px")
        comments.append("max: " + " | ".join(parts))
        comments.append(f"German: {own_px} px, {own_chars} characters" + (" in its longest line" if len(_lines(e.msgid)) > 1 else ""))
    if e.cp437:
        comments.append("encoding: cp437")
    return PoEntry(ctxt=e.ctxt, msgid=e.msgid, comments=comments, refs=e.refs)


def cmd_extract(args) -> int:
    _, entries = extract()
    fonts = textenc.Fonts(ROOT)
    OUT.mkdir(exist_ok=True)
    stale = False
    for domain, name, what, extra in (("game", "de.pot", "", ""), ("newspaper", "de.newspaper.pot", ": the match report sentences", NEWSPAPER_HEAD)):
        pos = [template_entry(fonts, e) for e in entries if e.domain == domain]
        text = po_text((TEMPLATE_HEAD.format(what=what) + extra).split("\n"), "de", pos)
        if domain == "game":
            text = text.rstrip() + "\n\n" + (OUT / "portable.pot").read_text(encoding="utf-8")
        path = OUT / name
        if args.check:
            if not path.exists() or path.read_text(encoding="utf-8") != text:
                print(f"{name} is not what the code gives: run `tools/i18n.py extract` and `tools/i18n.py update <lang>`")
                stale = True
        else:
            path.write_text(text, encoding="utf-8")
        print(f"{name}: {len(pos)} entries")
    return 1 if stale else 0


def lang_file(lang: str, override: str | None = None) -> Path:
    return Path(override) if override else OUT / f"{lang}.po"


LANG_HEAD = """# {name} translation of Bundesliga Manager Professional (Rust port) and Mod 2026.
#
# UNREVIEWED MACHINE DRAFT. Every entry marked "fuzzy" was written by a language model and
# has not been read by a native speaker. Remove the mark ("Needs work" in Poedit) once an
# entry is right. How to work on this file: docs/i18n/TRANSLATING.md.
#"""
LANG_NAMES = {"it": "Italian", "en": "English", "fr": "French", "es": "Spanish"}


def cmd_update(args) -> int:
    _, template = po_read(OUT / "de.pot")
    path = lang_file(args.lang, args.file_po)
    head, old = po_read(path) if path.exists() else ([], [])
    if not head:
        head = LANG_HEAD.format(name=LANG_NAMES.get(args.lang, args.lang)).split("\n")
    have = {(e.ctxt, e.msgid): e for e in old}
    out = []
    for t in template:
        o = have.pop((t.ctxt, t.msgid), None)
        if o:
            t.msgstr, t.flags, t.remarks = o.msgstr, [f for f in o.flags if f == "fuzzy"], o.remarks
        out.append(t)
    # A text that moved (another module asks for it now, or it got a name of its own)
    # starts from the translation its German wording had: the one of its module, else the
    # one all other places agree on. It is a draft again.
    known: dict = defaultdict(list)
    for e in old:
        if e.msgstr and not e.obsolete:
            known[e.msgid].append(e)
    for t in out:
        if t.msgstr or t.msgid not in known:
            continue
        module = t.ctxt.split("|")[0]
        same = [e for e in known[t.msgid] if e.ctxt.split("|")[0] == module]
        texts = {e.msgstr for e in (same or known[t.msgid])}
        if len(texts) == 1:
            t.msgstr, t.flags = texts.pop(), ["fuzzy"]
    gone = [e for e in have.values() if e.msgstr]
    for e in gone:
        e.obsolete, e.comments, e.refs = True, [], []
    po_write(path, head, args.lang, out + gone)
    done = sum(1 for e in out if e.msgstr)
    print(f"{path.name}: {len(out)} entries, {done} translated, {len(gone)} kept as obsolete")
    return 0


def cmd_apply(args) -> int:
    path = lang_file(args.lang, args.file_po)
    head, entries = po_read(path)
    by_id = {e.id: e for e in entries if not e.obsolete}
    n = 0
    for line in Path(args.file).read_text(encoding="utf-8").split("\n"):
        if not line.strip() or line.startswith("#"):
            continue
        ident, _, text = line.partition("\t")
        e = by_id.get(ident.strip())
        if e is None:
            print(f"unknown id {ident!r}", file=sys.stderr)
            continue
        text = text.rstrip("\r")
        # A third column says where the wording comes from (a foreign edition of the game,
        # with the source): it is kept with the entry as a remark.
        text, _, source = text.partition("\t")
        if source.strip():
            e.remarks = [r for r in e.remarks if not r.startswith("# source:")] + ["# source: " + source.strip()]
        # Blanks at the ends are part of some texts: "·" stands for one in a work list.
        e.msgstr = text.replace("·", " ").replace("\\n", "\n")
        if args.reviewed:
            e.flags = [f for f in e.flags if f != "fuzzy"]
        elif "fuzzy" not in e.flags:
            e.flags.append("fuzzy")
        n += 1
    po_write(path, head, args.lang, entries)
    print(f"{path.name}: {n} translations taken")
    return 0


def cmd_worklist(args) -> int:
    _, entries = po_read(lang_file(args.lang, args.file_po))
    todo = [e for e in entries if not e.obsolete and (args.all or not e.msgstr)]
    if args.part:
        k, n = (int(x) for x in args.part.split("/"))
        size = -(-len(todo) // n)
        todo = todo[(k - 1) * size : k * size]
    for e in todo:
        lim = e.limit()
        if lim.kind == "free":
            room = "free"
        elif lim.font:
            room = f"{lim.px}px/{textenc.FONT_NAMES[lim.font]}/{lim.kind}"
        else:
            room = f"{lim.chars}ch/{lim.kind}"
        info = " | ".join(x for x in (e.comments[0].split(" · ", 2)[-1], e.field_of("use"), e.field_of("note")[:120], e.field_of("slots")) if x)
        shown = e.msgid.replace("\n", "\\n")
        if shown != shown.strip(" "):
            shown = re.sub(r"^ +| +$", lambda m: "·" * len(m.group(0)), shown)
        cols = [e.id, room, info, shown]
        if args.all:
            cols.append(e.msgstr.replace("\n", "\\n"))
        print("\t".join(cols))
    return 0


# ---------------------------------------------------------------------------------------
# The checker
# ---------------------------------------------------------------------------------------


def check_entry(fonts: textenc.Fonts, lang: str, e: PoEntry) -> list[tuple[str, str]]:
    """The problems of one translated entry as (severity, message)."""
    out = []
    lim = e.limit()
    de, tr = e.msgid, e.msgstr
    cp437 = e.field_of("encoding") == "cp437"
    lead = lambda s: (len(s) - len(s.lstrip(" ")), len(s) - len(s.rstrip(" ")))
    # The mark after an ordinal number may end in a blank the German full stop does not need.
    mark = "|ordinal" in e.ctxt and lead(tr) == (0, 1)
    if lead(de) != lead(tr) and not mark:
        out.append(("error", f"blanks at the ends differ: German has {lead(de)[0]} before and {lead(de)[1]} after"))
    for sym in "$#^" if e.field_of("slots") else "":
        if de.count(sym) != tr.count(sym):
            out.append(("error", f"{tr.count(sym)} x '{sym}' instead of {de.count(sym)}"))
    if e.field_of("slots"):
        # The game fills names and numbers in the order the German text has them.
        order = lambda t: "".join(c for c in t if c in "$#")
        if order(de) != order(tr) and len(order(de)) == len(order(tr)):
            out.append(("error", f"'$' and '#' must stay in the German order {order(de)}"))
    slots_de, slots_tr = set(textenc.SLOT_BRACES.findall(de)), set(textenc.SLOT_BRACES.findall(tr))
    if slots_tr - slots_de:
        out.append(("error", "unknown slots " + " ".join(sorted(slots_tr - slots_de))))
    if lim.font:
        lines_de, lines_tr = _lines(de), _lines(tr)
        if len(lines_tr) > len(lines_de):
            out.append(("error", f"{len(lines_tr)} lines instead of {len(lines_de)}"))
        if e.field_of("forms"):
            # Singular and plural: each is drawn alone.
            lines_tr = [part for l in lines_tr for part in l.split("|")]
        missing: list = []
        widest = 0
        for l in lines_tr:
            data, miss = textenc.encode(l, lang, cp437)
            missing += miss
            widest = max(widest, fonts.px(lim.font, data))
            # A sign the German text has too is a slot the game fills (`#` is a number).
            gone = fonts.invisible(lim.font, data) - set(de)
            if gone:
                out.append(("warning", f"font {textenc.FONT_NAMES[lim.font]} has no glyph for {' '.join(sorted(gone))} (drawn as nothing)"))
        if lim.px and widest > lim.px:
            sev = "error" if lim.kind == "measured" or (lim.edge and widest > lim.edge) else "warning"
            edge = f", screen edge at {lim.edge} px" if lim.edge else ""
            out.append((sev, f"{widest} px, room is {lim.px} px ({lim.kind}{edge}): {widest - lim.px} px too wide"))
        bad = sorted({m for m in missing if textenc.fallback(m, lang) == "?" or m in "[]{|}~"})
        if bad:
            out.append(("error", "cannot be drawn: " + " ".join(bad)))
        if "table head" in e.field_of("use"):
            starts = lambda s: [fonts.px(lim.font, textenc.encode(s[: m.start()], lang, cp437)[0]) for m in re.finditer(r"\S+(?: \S+)*", s)]
            if starts(de) != starts(tr):
                out.append(("warning", f"columns start at {starts(tr)} px, in German at {starts(de)} px"))
        if de.upper() == de and tr.upper() != tr and re.search("[A-Z]", de):
            out.append(("warning", "German is in capitals, the translation is not"))
    elif lim.kind != "free" and lim.chars:
        n = _chars(tr)
        if n > lim.chars:
            out.append(("warning", f"{n} characters, room is {lim.chars} ({lim.kind})"))
    return out


def cmd_check(args) -> int:
    fonts = textenc.Fonts(ROOT)
    failed = False
    for lang in args.lang:
        path = Path(lang) if lang.endswith(".po") else lang_file(lang)
        code = path.name.split(".")[0]
        _, entries = po_read(path)
        template = {(e.ctxt, e.msgid): e for e in po_read(OUT / "de.pot")[1]}
        counts: Counter = Counter()
        accents: Counter = Counter()
        for e in entries:
            if e.obsolete:
                continue
            src = template.get((e.ctxt, e.msgid))
            if src is None:
                print(f"{path.name}: {e.id} is not in de.pot (run `tools/i18n.py update {code}`): {e.msgid!r}")
                counts["unknown"] += 1
                continue
            if not e.msgstr:
                counts["untranslated"] += 1
                continue
            counts["fuzzy" if e.fuzzy else "reviewed"] += 1
            src.msgstr = e.msgstr  # limits always come from the template
            for ch in e.msgstr:
                if ord(ch) > 0x7E and ch not in "ÄÖÜäöüß€" and ch not in textenc.TO_ACCENT:
                    accents[ch] += 1
            for sev, msg in check_entry(fonts, code, src):
                if sev == "warning" and args.errors_only:
                    continue
                counts[sev] += 1
                print(f"{sev.upper():7} {e.id} [{e.ctxt}] {e.msgid!r} -> {e.msgstr!r}: {msg}")
        total = sum(counts[k] for k in ("fuzzy", "reviewed", "untranslated"))
        print(
            f"{path.name}: {total} entries, {counts['reviewed']} reviewed, {counts['fuzzy']} drafts, "
            f"{counts['untranslated']} untranslated; {counts['error']} errors, {counts['warning']} warnings"
        )
        if accents:
            print("  characters the classic fonts lack (drawn by the fallback): " + " ".join(f"{c}x{n}" for c, n in accents.most_common()))
        failed = failed or counts["error"] > 0 or counts["unknown"] > 0
    return 1 if failed else 0


def cmd_stats(_args) -> int:
    for name in ("de.pot", "de.newspaper.pot"):
        _, entries = po_read(OUT / name)
        kinds = Counter()
        for e in entries:
            lim = e.limit()
            kinds[lim.kind + (" (pixels)" if lim.font else " (characters)" if lim.kind != "free" else "")] += 1
        print(f"{name}: {len(entries)} entries; limits: " + ", ".join(f"{k} {v}" for k, v in sorted(kinds.items())))
    for path in sorted(OUT.glob("*.po")):
        _, entries = po_read(path)
        live = [e for e in entries if not e.obsolete]
        done = [e for e in live if e.msgstr]
        print(f"{path.name}: {len(live)} entries, {len(done)} translated ({sum(1 for e in done if e.fuzzy)} drafts, "
              f"{sum(1 for e in done if not e.fuzzy)} reviewed), {len(live) - len(done)} untranslated")
    return 0


# ---------------------------------------------------------------------------------------
# Inventory and glyphs
# ---------------------------------------------------------------------------------------


def cmd_inventory(args) -> int:
    sources, entries = extract()
    fonts = textenc.Fonts(ROOT)
    lits = [l for s in sources for l in s.literals]
    texts = [l for l in lits if not l.reject]
    if args.rejects:
        for l in lits:
            if l.reject and l.reject != "test code":
                print(f"{l.path}:{l.line}\t{l.reject}\t{l.kind}\t{l.value.decode('utf-8' if l.kind == 'str' else 'latin-1')[:70]!r}")
        return 0
    if args.list:
        for l in texts:
            shown = l.value.decode("utf-8") if l.kind == "str" else textenc.decode(l.value)
            print(f"{l.path}:{l.line}\t{'mod' if l.mod else 'original'}\t{l.kind}\t{','.join(sorted(l.tags))}\t{l.item}\t{shown!r}")
        return 0

    def table(title, rows, head):
        print(f"\n### {title}\n\n| " + " | ".join(head) + " |")
        print("|" + "|".join("---" if k == 0 else "---:" for k in range(len(head))) + "|")
        for r in rows:
            print("| " + " | ".join(str(x) for x in r) + " |")

    size = lambda ls: sum(len(l.value.decode("utf-8", "replace")) if l.kind == "str" else len(l.value) for l in ls)
    words = sum(len(re.findall(rb"[^\s^]+", l.value)) for l in texts)
    print("# Text inventory (`tools/i18n.py inventory`)")
    print(f"\n{len(lits)} string literals in `crates/*/src`, {sum(1 for l in lits if l.reject == 'test code')} of them in test "
          f"code; **{len(texts)} texts** ({size(texts)} characters, about {words} words) in {len(entries)} entries "
          f"(a text that occurs several times in one module is one entry).")
    by: dict = defaultdict(list)
    for l in texts:
        by[l.path.split("/")[1]].append(l)
    rows = []
    for crate, ls in sorted(by.items()) + [("**all**", texts)]:
        o, m = [l for l in ls if not l.mod], [l for l in ls if l.mod]
        rows.append((crate, len(o), size(o), len(m), size(m), len(ls), size(ls)))
    table("Texts per crate", rows, ("crate", "original", "chars", "Mod 2026", "chars", "total", "chars"))
    by = defaultdict(list)
    for l in texts:
        by[module_of(l.path)].append(l)
    rows = []
    for mod, ls in sorted(by.items(), key=lambda kv: -len(kv[1])):
        o = sum(1 for l in ls if not l.mod)
        b = sum(1 for l in ls if l.kind == "bytes")
        rows.append((f"`{mod}`", o, len(ls) - o, b, len(ls) - b, len(ls), size(ls)))
    table("Texts per module", rows, ("module", "original", "Mod 2026", "game bytes", "UTF-8", "total", "chars"))
    names = [
        ("enc:ascii", "byte text, ASCII only"),
        ("enc:game-slots", "byte text with German letters in the font's slots (`[ ] { | } ~`)"),
        ("enc:cp437", "byte text with German letters in CP437 (`\\x84` ...)"),
        ("enc:euro", "byte text with the euro code `\\xd5`"),
        ("scrambled", "byte text stored scrambled (XOR 0xc8, authors' panel)"),
        ("enc:utf8", "UTF-8 text"),
        ("tpl:original", "template with the original's slots (`$` name, `#` number, `^` line break)"),
        ("tpl:braces", "template with `{name}` slots (match reports)"),
        ("fragment", "fragment: blank at an end, or ends with `:`/`=` (joined to other text)"),
        ("columns", "column layout by runs of blanks (table heads)"),
        ("picture:icons", "caption drawn into the classic icon sheet (mod data generator)"),
        ("picture:hd", "label painted into HD artwork"),
    ]
    rows = []
    for tag, name in names:
        ls = [l for l in texts if tag in l.tags]
        rows.append((name, sum(1 for l in ls if not l.mod), sum(1 for l in ls if l.mod), len(ls)))
    table("Encodings and composition", rows, ("property", "original", "Mod 2026", "total"))
    several = [e for e in entries if len(e.fonts) > 1]
    print(f"\n{len(several)} entries are drawn in more than one font: " + ", ".join(f"{e.msgid!r} ({e.ctxt})" for e in several[:12]))
    kinds: Counter = Counter()
    known = Counter()
    for e in entries:
        lim = limit_of(fonts, e)
        kinds[(e.domain, lim.kind, "pixels" if lim.font else "characters" if lim.kind != "free" else "-")] += 1
        if e.font:
            known[(textenc.FONT_NAMES[e.font], "set by the code" if e.font_known else "assumed")] += 1
    table("Limits of the entries", [(d, k, u, n) for (d, k, u), n in sorted(kinds.items())], ("file", "limit", "unit", "entries"))
    table("Fonts of the entries", [(f, k, n) for (f, k), n in sorted(known.items())], ("font", "how known", "entries"))
    rej = Counter(l.reject for l in lits if l.reject)
    table("Literals not counted", sorted(rej.items(), key=lambda kv: -kv[1]), ("reason", "literals"))
    used = Counter(ch for l in texts if l.kind == "str" for ch in l.value.decode("utf-8") if ord(ch) > 0x7E)
    print("\nNon-ASCII characters in the UTF-8 texts: " + " ".join(f"{c}×{k}" for c, k in used.most_common()))
    opts = Counter()
    for s in sources:
        if "/tests" not in s.path:
            opts[s.path] += len(re.findall(r"\bGAME_OPTION_[AB]\b", s.text))
    n = sum(opts.values())
    print(f"\n`GAME_OPTION_A`/`GAME_OPTION_B` (the original's edition switch) is named {n} times in {sum(1 for v in opts.values() if v)} files.")
    return 0


ALPHABETS = {
    "English": "£",
    "French": "àâæçéèêëîïôœùûüÿÀÂÆÇÉÈÊËÎÏÔŒÙÛÜŸ«»",
    "Italian": "àèéìòùÀÈÉÌÒÙ",
    "Spanish": "áéíóúüñÁÉÍÓÚÜÑ¿¡",
    "German (present)": "äöüßÄÖÜ€",
}


def cmd_glyphs(_args) -> int:
    fonts = textenc.Fonts(ROOT)
    print("# Glyphs (`tools/i18n.py glyphs`)\n")
    print("The bitmap fonts have 95 slots (codes 0x20..0x7e). Seven hold German letters instead of")
    print("`[ \\ ] { | } ~`, which therefore cannot be drawn; the mod adds a euro glyph.\n")
    print("| font | height | slots with a blank glyph (drawn as nothing) |\n|---|---:|---|")
    for num, name in textenc.FONT_NAMES.items():
        blank = "".join(chr(c) for c in sorted(fonts.blank[num]) if 0x20 < c < 0x7F)
        print(f"| {num} {name} | {fonts.height[num]} | `{blank}` |")
    lower = [c for c in range(0x61, 0x7B) if fonts.width[3][c] == fonts.width[3][c - 0x20]]
    print(f"\nnewbold draws {len(lower)} of 26 lower-case letters with the width of their capitals (it has capitals only).")
    ttf = ROOT / "HD/fonts/Tektur.ttf"
    have = textenc.cmap(ttf) if ttf.exists() else set()
    slot_chars = set(" !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ^_`abcdefghijklmnopqrstuvwxyzÄÖÜäöüß€")
    print("\n| language | needs beyond ASCII | missing in micro4/flow/newbold | missing in Tektur (HD) |\n|---|---|---|---|")
    for lang, chars in ALPHABETS.items():
        miss_bitmap = "".join(c for c in chars if c not in slot_chars)
        miss_ttf = "".join(c for c in chars if ord(c) not in have) if have else "?"
        print(f"| {lang} | `{chars}` | {'`' + miss_bitmap + '`' if miss_bitmap else 'none'} | {'`' + miss_ttf + '`' if miss_ttf else 'none'} |")
    if have:
        blocks = [("Latin-1 letters", range(0xC0, 0x100)), ("Latin Extended-A", range(0x100, 0x180)), ("Greek", range(0x391, 0x3CA)), ("Cyrillic", range(0x410, 0x450))]
        print(f"\nTektur maps {len(have)} code points: " + ", ".join(f"{n} {sum(1 for c in r if c in have)}/{len(r)}" for n, r in blocks) + ".")
    return 0


ASKING = {"text!", "text_str!", "tr", "tr_dyn", "tr_str"}


def cmd_coverage(args) -> int:
    """Which texts the code asks the language layer for. A literal counts when it stands
    inside `text!(...)`; a text constant when its name does somewhere in its crate, or the
    line that draws it carries the note `// i18n: asked` (for a text that reaches `text!`
    through a local name the tool cannot follow)."""
    sources, _ = extract()
    asked_names: dict = defaultdict(set)  # crate -> names inside text!(...)
    for s in sources:
        crate = s.path.split("/")[1]
        for c in s.calls:
            if c.name in ASKING:
                asked_names[crate].update(re.findall(r"\b[A-Z][A-Z0-9_]{2,}\b", s.text[c.start : c.end]))
        for m in re.finditer(r"//\s*i18n:\s*asked\s+([A-Z0-9_ ,]+)", s.text):
            asked_names[crate].update(x.strip() for x in m.group(1).split(","))
    total = Counter()
    left: dict = defaultdict(list)
    for s in sources:
        if args.paths and not any(s.path.endswith(p) or p in s.path for p in args.paths):
            continue
        crate = s.path.split("/")[1]
        for l in s.literals:
            if l.reject or module_of(l.path).startswith("bmp_game::match_report"):
                continue
            direct = any(f.name in ASKING for f in l.frames)
            named = l.item_kind == "const" and l.item in asked_names[crate]
            total[(s.path, direct or named)] += 1
            if not (direct or named):
                shown = l.value.decode("utf-8") if l.kind == "str" else textenc.decode(l.value)
                left[s.path].append(f"  {l.path}:{l.line}  {l.item or '-'}  {shown!r}")
    paths = sorted({p for p, _ in total})
    done = sum(n for (_, ok), n in total.items() if ok)
    for p in paths:
        ok, no = total[(p, True)], total[(p, False)]
        print(f"{p}: {ok} asked, {no} not")
        if args.list or args.paths:
            print("\n".join(left[p]))
    print(f"total: {done} of {sum(total.values())} texts are asked through the language layer")
    return 0


def cmd_pseudo(args) -> int:
    """Writes a language file in which every text is its German text with the letters
    A..Z turned by 13 places: a text that shows up unturned in the game has not been asked
    through the language layer."""
    head, entries = po_read(OUT / "de.pot")
    rot = lambda t: re.sub(r"\{[^}]*\}|[A-Za-z]", lambda m: m.group() if len(m.group()) > 1 else chr((ord(m.group()) - (65 if m.group() < "a" else 97) + 13) % 26 + (65 if m.group() < "a" else 97)), t)
    for e in entries:
        e.msgstr = rot(e.msgid)
    po_write(Path(args.out), [l.replace("de.pot", "pseudo") for l in head], "xx", entries)
    print(f"{args.out}: {len(entries)} entries")
    return 0


def cmd_drawn(args) -> int:
    """Reads a log of the texts a run of the game drew (BMP_TEXT_LOG=<file>) in the language
    of `tools/i18n.py pseudo` and lists those that still hold a German text of the template."""
    _, entries = po_read(OUT / "de.pot")
    words = {}
    for e in entries:
        for part in re.split(r"[\n^]", e.msgid):
            core = part.strip(" :.!?()-=,")
            if len(re.findall(r"[A-Za-zÄÖÜäöüß]", core)) >= 4 and not re.fullmatch(r"[\W\d]*", core):
                words.setdefault(core, e)
    seen: dict = {}
    for line in Path(args.log).read_text(encoding="utf-8", errors="replace").split("\n"):
        if line and line not in seen:
            # A whole text, or a longer one inside a short line: the mod's newspaper prose is
            # German on purpose and holds many of the short words.
            body = line.strip()
            hits = [
                w
                for w in words
                if w in line
                and (
                    body.strip(" :.!?()-=,") == w
                    or (len(body) <= len(w) + 14 and (" " in w or len(w) >= 8))
                    or (" " in w and len(w) >= 12)
                )
            ]
            if hits:
                seen[line] = max(hits, key=len)
    by: dict = defaultdict(list)
    for line, w in seen.items():
        by[words[w].ctxt].append((w, line))
    for ctxt in sorted(by):
        print(f"{ctxt}: {len(by[ctxt])}")
        for w, line in sorted(by[ctxt])[: args.limit]:
            print(f"   {w!r} in {line!r}")
    print(f"{len(seen)} drawn texts still hold a German text of the template")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="Translation tool of the game; see docs/i18n/TRANSLATING.md.")
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("extract")
    p.add_argument("--check", action="store_true", help="write nothing; fail when the templates are not what the code gives")
    p.set_defaults(fn=cmd_extract)
    p = sub.add_parser("update")
    p.add_argument("lang")
    p.add_argument("--file", dest="file_po", help="work on this .po file instead of translations/<lang>.po")
    p.set_defaults(fn=cmd_update)
    p = sub.add_parser("check")
    p.add_argument("lang", nargs="+", help="a language code, or the path of a .po file")
    p.add_argument("--errors-only", action="store_true")
    p.set_defaults(fn=cmd_check)
    sub.add_parser("stats").set_defaults(fn=cmd_stats)
    p = sub.add_parser("inventory")
    p.add_argument("--list", action="store_true", help="every counted text")
    p.add_argument("--rejects", action="store_true", help="the literals not counted, with the reason")
    p.set_defaults(fn=cmd_inventory)
    sub.add_parser("glyphs").set_defaults(fn=cmd_glyphs)
    p = sub.add_parser("coverage")
    p.add_argument("paths", nargs="*", help="only these files; lists their texts that are not asked")
    p.add_argument("--list", action="store_true")
    p.set_defaults(fn=cmd_coverage)
    p = sub.add_parser("pseudo")
    p.add_argument("out")
    p.set_defaults(fn=cmd_pseudo)
    p = sub.add_parser("drawn")
    p.add_argument("log")
    p.add_argument("--limit", type=int, default=40)
    p.set_defaults(fn=cmd_drawn)
    p = sub.add_parser("worklist")
    p.add_argument("lang")
    p.add_argument("--part", help="k/n: the k-th of n equal parts")
    p.add_argument("--all", action="store_true", help="also the translated entries, with their translation")
    p.add_argument("--file", dest="file_po", help="work on this .po file instead of translations/<lang>.po")
    p.set_defaults(fn=cmd_worklist)
    p = sub.add_parser("apply")
    p.add_argument("lang")
    p.add_argument("file")
    p.add_argument("--reviewed", action="store_true", help="take the lines as reviewed instead of as drafts")
    p.add_argument("--file", dest="file_po", help="work on this .po file instead of translations/<lang>.po")
    p.set_defaults(fn=cmd_apply)
    args = ap.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    sys.exit(main())
