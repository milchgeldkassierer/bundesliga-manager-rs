"""A small reader of Rust source text for tools/i18n.py: string literals with what
surrounds them (item, doc comment, enclosing calls), calls of the text drawing helpers,
and integer constants. It is no Rust parser: it knows comments, literals, brackets and
a few keywords, which is enough for the straight-line code of the game's screens."""

from __future__ import annotations

import re
from dataclasses import dataclass, field

IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
RAW = re.compile(r'(b?)r(#*)"')
ITEM_NAME = re.compile(r"\s+(?:mut\s+)?([A-Za-z_][A-Za-z0-9_]*)")
NOTE = re.compile(r"//\s*i18n:\s*(.*)")


@dataclass
class Frame:
    """An open bracket."""

    char: str
    name: str  # identifier right before the bracket ("centered", "pools!", "WinBig")
    start: int
    end: int = -1
    mod: bool = False  # a MOD2026 comment was seen inside
    test: bool = False
    is_fn: bool = False
    is_match: bool = False
    doc: str = ""
    parent: "Frame | None" = None


@dataclass
class Literal:
    path: str
    line: int
    start: int
    end: int
    kind: str  # "bytes" or "str"
    value: bytes
    frames: list  # enclosing frames, outermost first
    mod: bool
    in_test: bool
    context: str
    item: str = ""  # const/static name, or the enclosing fn
    item_kind: str = ""  # "const" or "fn"
    doc: str = ""
    index: int = 0  # position among the literals of its item
    note: str = ""  # an `// i18n:` annotation above it
    reject: str = ""
    tags: set = field(default_factory=set)

    def enclosing(self) -> str:
        """The innermost call or macro the literal is an argument of."""
        for f in reversed(self.frames):
            if f.char in "([" and f.name:
                return f.name
            if f.char == "{":
                return f.name if f.name.endswith("!") else ""
        return ""

    def fn(self) -> "Frame | None":
        for f in reversed(self.frames):
            if f.is_fn:
                return f
        return None


@dataclass
class Source:
    path: str
    text: str
    literals: list
    calls: list  # every closed "(" frame with a name
    fns: list  # fn body frames
    fonts: list  # (offset, font number) of `set_font(n)` calls
    file_mod: bool


def unescape(body: str, byte: bool) -> bytes:
    out = bytearray()
    i, n = 0, len(body)
    while i < n:
        c = body[i]
        if c != "\\":
            out += c.encode("utf-8")
            i += 1
            continue
        e = body[i + 1] if i + 1 < n else ""
        i += 2
        if e == "n":
            out.append(10)
        elif e == "r":
            out.append(13)
        elif e == "t":
            out.append(9)
        elif e == "0":
            out.append(0)
        elif e in "\\'\"":
            out += e.encode()
        elif e == "x":
            v = int(body[i : i + 2], 16)
            out += bytes([v]) if byte else chr(v).encode("utf-8")
            i += 2
        elif e == "u":
            j = body.index("}", i)
            out += chr(int(body[i + 1 : j], 16)).encode("utf-8")
            i = j + 1
        elif e == "\n":
            while i < n and body[i] in " \t\r\n":
                i += 1
        else:
            out += ("\\" + e).encode("utf-8")
    return bytes(out)


def _skip_string(src: str, k: int) -> int:
    k += 1
    while src[k] != '"':
        k += 2 if src[k] == "\\" else 1
    return k + 1


def scan(path: str, src: str, mod_prefixes: tuple) -> Source:
    lines = src.split("\n")
    file_mod = path.startswith(mod_prefixes)
    for l in lines[:40]:
        if l.startswith("//!"):
            file_mod = file_mod or "MOD2026" in l
        elif l.strip() and not l.startswith("//"):
            break
    out = Source(path, src, [], [], [], [], file_mod)
    stack: list[Frame] = []
    i, n, line = 0, len(src), 1
    pending_test = -1  # depth at which a `#[cfg(test)]` waits for its item
    item_mod = False
    last_ident, prev_sig, arrow_ident = "", "", ""
    doc: list[str] = []
    note, note_depth = "", 0
    saw_match = False
    pending_fn: tuple | None = None  # (name, doc, depth)
    const: tuple | None = None  # (name, doc, depth, count)
    counts: dict = {}

    def word_before(k: int) -> bool:
        return k > 0 and (src[k - 1].isalnum() or src[k - 1] == "_")

    def add(kind: str, value: bytes, start: int, end: int, at_line: int):
        fn = next((f for f in reversed(stack) if f.is_fn), None)
        if const:
            item, kind_, d = const[0], "const", const[1]
        elif fn:
            item, kind_, d = fn.name, "fn", fn.doc
        else:
            item, kind_, d = "", "", ""
        key = (item, kind_, fn.start if fn else -1)
        counts[key] = counts.get(key, 0) + 1
        out.literals.append(
            Literal(
                path=path,
                line=at_line,
                start=start,
                end=end,
                kind=kind,
                value=value,
                frames=list(stack),
                mod=file_mod or item_mod or any(f.mod for f in stack),
                in_test=any(f.test for f in stack),
                context=lines[at_line - 1].strip(),
                item=item,
                item_kind=kind_,
                doc=d,
                index=counts[key] - 1,
                note=note,
            )
        )

    while i < n:
        c = src[i]
        if c == "\n":
            line += 1
            i += 1
            continue
        if c in " \t\r":
            i += 1
            continue
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            text = src[i:j]
            if "MOD2026" in text:
                if stack:
                    stack[-1].mod = True
                else:
                    item_mod = True
            m = NOTE.match(text)
            if m:
                note, note_depth = m.group(1).strip(), len(stack)
            elif text.startswith("///"):
                doc.append(text[3:].strip())
            i = j
            continue
        if src.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if src.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif src.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            line += src.count("\n", i, j)
            i = j
            continue
        if c == "#" and (src.startswith("#[", i) or src.startswith("#![", i)):
            k = src.index("[", i)
            depth = 0
            while k < n:
                if src[k] == "[":
                    depth += 1
                elif src[k] == "]":
                    depth -= 1
                    if depth == 0:
                        break
                elif src[k] == '"':
                    k = _skip_string(src, k)
                    continue
                k += 1
            attr = src[i : k + 1]
            if re.search(r"cfg\s*\(\s*(?:all\s*\(\s*)?test\b", attr):
                pending_test = len(stack)
            line += attr.count("\n")
            i = k + 1
            continue
        m = RAW.match(src, i)
        if m and not word_before(i):
            hashes = m.group(2)
            end = src.index('"' + hashes, m.end())
            body = src[m.end() : end]
            stop = end + 1 + len(hashes)
            add("bytes" if m.group(1) else "str", body.encode("utf-8"), i, stop, line)
            line += body.count("\n")
            i, prev_sig = stop, '"'
            continue
        if c == '"' or (src.startswith('b"', i) and not word_before(i)):
            byte = c == "b"
            start = i + (2 if byte else 1)
            j = start
            while src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            body = src[start:j]
            add("bytes" if byte else "str", unescape(body, byte), i, j + 1, line)
            line += body.count("\n")
            i, prev_sig = j + 1, '"'
            continue
        if c == "'" or (src.startswith("b'", i) and not word_before(i)):
            j = i + (2 if c == "b" else 1)
            if src[j] == "\\":
                i = src.index("'", j + 2) + 1
            elif j + 1 < n and src[j + 1] == "'":
                i = j + 2
            else:
                i = j  # a lifetime
            prev_sig = "'"
            continue
        m = IDENT.match(src, i)
        if m:
            word = m.group(0)
            i = m.end()
            if word in ("const", "static") and (mm := ITEM_NAME.match(src, i)):
                nxt = src[mm.end() : mm.end() + 1]
                if mm.group(1) != "fn" and nxt == ":":
                    const = (mm.group(1), " ".join(doc), len(stack))
                    doc = []
            elif word == "fn" and (mm := ITEM_NAME.match(src, i)):
                pending_fn = (mm.group(1), " ".join(doc), len(stack))
                doc = []
            elif word == "match":
                saw_match = True
            last_ident = word
            if i < n and src[i] == "!" and not src.startswith("!=", i):
                last_ident += "!"
                i += 1
            prev_sig = "a"
            continue
        if src.startswith("=>", i):
            arrow_ident = last_ident if prev_sig == "a" else ""
            i += 2
            prev_sig = "=>"
            continue
        if c in "([{":
            name = last_ident if prev_sig == "a" else (arrow_ident if prev_sig == "=>" else "")
            f = Frame(c, name, i, parent=stack[-1] if stack else None)
            if c == "{":
                if pending_test == len(stack):
                    f.test, pending_test = True, -1
                if pending_fn and pending_fn[2] == len(stack):
                    f.is_fn, f.name, f.doc = True, pending_fn[0], pending_fn[1]
                    pending_fn = None
                    out.fns.append(f)
                elif saw_match:
                    f.is_match = True
                saw_match = False
                doc = []
            stack.append(f)
            last_ident = ""
        elif c in ")]}":
            if stack:
                f = stack.pop()
                f.end = i
                if f.char == "(" and f.name:
                    out.calls.append(f)
                    if f.name == "set_font":
                        arg = src[f.start + 1 : i].rsplit(",", 1)[-1].strip()
                        if arg.isdigit():
                            out.fonts.append((f.start, int(arg)))
            if len(stack) < note_depth:
                note = ""
            if c == "}":
                doc = []
                if not stack:
                    item_mod = False
                if const and len(stack) < const[2]:
                    const = None
        elif c == ";":
            if const and len(stack) == const[2]:
                const = None
            if pending_fn and pending_fn[2] == len(stack):
                pending_fn = None  # a declaration without a body
            if pending_test == len(stack):
                pending_test = -1
            doc = []
            # The `;` of an array type (`[&[u8]; 31]`) is inside a bracket and ends nothing.
            if len(stack) <= note_depth:
                note = ""
            saw_match = False
            if not stack:
                item_mod = False
        elif c == "," and len(stack) == note_depth:
            note = ""
        prev_sig = c
        i += 1
    return out


def split_args(src: str, start: int, end: int) -> list[tuple[int, int]]:
    """The spans of the top-level arguments between the brackets at `start` and `end`."""
    spans, depth, a, i = [], 0, start + 1, start + 1
    while i < end:
        c = src[i]
        if c == '"':
            i = _skip_string(src, i)
            continue
        if c == "'" and i + 2 < end and (src[i + 2] == "'" or src[i + 1] == "\\"):
            i = src.index("'", i + 2) + 1
            continue
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        elif c == "," and depth == 0:
            spans.append((a, i))
            a = i + 1
        i += 1
    if src[a:end].strip():
        spans.append((a, end))
    return spans


INT_CONST = re.compile(
    r"\bconst\s+([A-Z_][A-Z0-9_]*)\s*:\s*(?:i8|i16|i32|i64|u8|u16|u32|u64|usize|isize)\s*=\s*([^;]+);"
)
INT_ARRAY = re.compile(
    r"\bconst\s+([A-Z_][A-Z0-9_]*)\s*:\s*\[\s*(?:i8|i16|i32|u8|u16|u32|usize)\s*;[^\]]+\]\s*=\s*\[([^\];]+)\]\s*;"
)
SUFFIX = re.compile(r"\b(0x[0-9a-fA-F_]+|\d[\d_]*)(?:i8|i16|i32|i64|u8|u16|u32|u64|usize|isize)\b")
CAST = re.compile(r"\s+as\s+(?:i8|i16|i32|i64|u8|u16|u32|u64|usize|isize)\b")
SAFE = re.compile(r"[0-9a-fA-FxX+\-*/() \t\n]*")


class Consts:
    """Integer constants of the sources, evaluated on demand."""

    def __init__(self):
        self.exprs: dict = {}  # (path, name) -> expression text
        self.arrays: dict = {}
        self.by_name: dict = {}

    def add_source(self, path: str, src: str):
        for m in INT_CONST.finditer(src):
            self.exprs[(path, m.group(1))] = m.group(2)
            self.by_name.setdefault(m.group(1), []).append(path)
        for m in INT_ARRAY.finditer(src):
            self.arrays[(path, m.group(1))] = [e.strip() for e in m.group(2).split(",") if e.strip()]
            self.by_name.setdefault(m.group(1), []).append(path)

    def _home(self, path: str, name: str) -> str | None:
        if (path, name) in self.exprs or (path, name) in self.arrays:
            return path
        homes = set(self.by_name.get(name, []))
        return homes.pop() if len(homes) == 1 else None

    def eval(self, path: str, expr: str, depth: int = 0) -> int | None:
        if depth > 8:
            return None
        e = SUFFIX.sub(r"\1", expr)
        e = CAST.sub("", e)
        e = re.sub(r"\bi16::from\(([^()]*)\)", r"(\1)", e)

        def array(m):
            home = self._home(path, m.group(1))
            items = self.arrays.get((home, m.group(1))) if home else None
            idx = int(m.group(2), 0)
            v = self.eval(home, items[idx], depth + 1) if items and idx < len(items) else None
            return str(v) if v is not None else "?"

        e = re.sub(r"\b([A-Z_][A-Z0-9_]*)\[(\d+|0x[0-9a-f]+)\]", array, e)

        def name(ident: str) -> str:
            home = self._home(path, ident)
            if home is None or (home, ident) not in self.exprs:
                return "?"
            v = self.eval(home, self.exprs[(home, ident)], depth + 1)
            return str(v) if v is not None else "?"

        e = re.sub(r"(?:\b[a-z_][a-z0-9_]*::)*\b([A-Z][A-Z0-9_]*)\b", lambda m: name(m.group(1)), e)
        e = re.sub(r"(?<=[0-9a-fA-F])_(?=[0-9a-fA-F])", "", e)
        if "?" in e or not SAFE.fullmatch(e) or not e.strip():
            return None
        try:
            v = eval(e.replace("/", "//"), {"__builtins__": {}})  # digits and operators only
        except Exception:
            return None
        return v if isinstance(v, int) else None

