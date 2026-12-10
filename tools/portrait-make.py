#!/usr/bin/env python3
"""Converts photos of coaches into the Mod 2026 manager portraits and writes the portrait sheets.

Usage: tools/portrait-make.py [--data DIR] [--cache DIR] [--preview FILE]

Writes docs/mod2026/portraits/sheet.png, the mod's own portraits (each 40x40 in cells of 41
pixels, as in the original's PIC/0.VGA, which the mod generator puts them behind), and
docs/mod2026/portraits/hires/sheet.png, the same sheet at twice the size for the 2x display
layer. Both are indexed PNGs with one palette: entries 0..31 of 1.PAL, black, the mod's crest
colours 64..127 (read from docs/mod2026/crests/80.png) and the portrait colours from 128 on,
which this tool chooses.

The original's four portraits are not written: they are the game's artwork. The tool reads
PIC/0.VGA of the data directory (default $BMP_DATA) only for the palette entries the
original's portraits use, and for the preview, which shows them and their Scale2x (EPX)
image, as the game shows them in the 2x display, next to the mod's.

The mod's portraits are made from the photos of docs/mod2026/portraits/SOURCES.md. The tool
downloads each photo once from Wikimedia Commons, 800 pixels wide, into the cache directory
(default ~/.cache/bmp-portrait-photos; the photos are never committed). For each it

1. cuts out the square of the row and removes the photo's background (rembg, model
   u2net_human_seg), also everything outside a head-and-shoulders outline;
2. tints a black-and-white photo in skin colours, stretches the levels of the person, brings
   the face to a middle brightness and moves the colour of the skin most of the way to one
   skin tone, so the faces of all photos match;
3. smooths the picture with a median filter, which gives the flat patches of a painted
   portrait;
4. scales it to 80x80 and to 40x40 (Lanczos) onto the blue of the original portraits'
   background, with a hard edge.

The portrait colours are a median cut of the persons' pixels of all 80x80 portraits, in the
6-bit precision of the VGA DAC. Every pixel of a person gets the nearest colour (CIE Lab) of
the colours the original portraits use and the portrait colours, without dithering. Nothing is
random, so two runs with the same photos and the same rembg model write the same files.
Needs Pillow, NumPy and rembg (with onnxruntime).
"""
import argparse
import os
import re
import struct
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter, ImageOps

REPO = Path(__file__).resolve().parent.parent
OUT = REPO / "docs" / "mod2026" / "portraits"
SOURCES = OUT / "SOURCES.md"
CREST_PALETTE = REPO / "docs" / "mod2026" / "crests" / "80.png"
# A portrait and the cell it stands in.
SIZE, PITCH = 40, 41
ORIGINALS = 4
# The background of the original portraits and its palette entry.
BACKGROUND, BACKGROUND_INDEX = (0, 0, 113), 8
# The palette: the crest colours, then the portrait colours.
MOD_FIRST, PORTRAIT_FIRST, PORTRAIT_COLOURS = 64, 128, 48
PHOTO_WIDTH = 800
# The side of the square the photo is worked on before it is scaled down.
WORK = 480
# The side of the median filter that smooths the picture, in pixels of the work square.
SMOOTH = 7
# The brightness the middle of the face is brought towards (0..1), and the limits of the
# gamma that does it: a dark face stays darker than a light one.
FACE_BRIGHTNESS, GAMMA_LIMITS = 0.52, (0.8, 1.3)
# The original's reds and orange (a bow tie, a jersey) are far stronger than any skin: a pixel gets one
# only when its own largest and smallest channel differ by at least this much.
ORIGINAL_REDS, RED_CHROMA = (16, 17, 18, 19), 130
# The skin tone the faces are moved towards, and how far (0..1).
SKIN, SKIN_STRENGTH = (200, 158, 128), 0.75
# The colour saturation kept.
SATURATION = 0.85
REMBG_MODEL = "u2net_human_seg"
USER_AGENT = "bmp-remake-portrait-convert/1.0 (portrait conversion for a private game mod)"
SOURCE_ROW = re.compile(
    r"^\| (\d+) \| ([^|]+) \| (https://commons\.wikimedia\.org/wiki/File:\S+) \| ([^|]+) \| ([^|]+)"
    r" \| ([\d.]+) ([\d.]+) ([\d.]+)( bw)? \| \d{4}-\d\d-\d\d \|$"
)


def decode_rle(data):
    """The .VGA RLE stream (docs/re/vga.md)."""
    out, i = bytearray(), 0
    while True:
        head = data[i]
        i += 1
        if head & 0x80 == 0:
            out += data[i : i + head + 1]
            i += head + 1
        elif head & 0x7F == 0:
            return bytes(out)
        else:
            out += bytes([data[i]]) * ((head & 0x7F) + 1)
            i += 1


def read_vga(path):
    data = path.read_bytes()
    width, height, packed_len = struct.unpack_from("<HHH", data)
    return width, height, decode_rle(data[6 : 6 + packed_len])


def sources():
    """The rows of SOURCES.md: (slot, photo page, crop, black-and-white)."""
    rows = []
    for line in SOURCES.read_text(encoding="utf-8").splitlines():
        if line.startswith("| ") and not line.startswith(("| Slot", "| ---")):
            m = SOURCE_ROW.match(line)
            if not m:
                sys.exit(f"{SOURCES}: bad row: {line}")
            crop = tuple(float(m.group(i)) for i in (6, 7, 8))
            rows.append((int(m.group(1)), m.group(3), crop, m.group(9) is not None))
    slots = [row[0] for row in rows]
    if slots != list(range(ORIGINALS + 1, ORIGINALS + 1 + len(rows))):
        sys.exit(f"{SOURCES}: the slots must count up from {ORIGINALS + 1}")
    return rows


def fetch(slot, page, cache):
    """The photo of `page`, PHOTO_WIDTH pixels wide, from the cache or from Commons."""
    path = cache / f"{slot}.jpg"
    if not path.exists():
        name = page.split("/wiki/File:", 1)[1]
        url = f"https://commons.wikimedia.org/wiki/Special:FilePath/{name}?width={PHOTO_WIDTH}"
        for attempt in range(5):
            request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
            try:
                with urllib.request.urlopen(request, timeout=60) as response:
                    data = response.read()
                break
            except urllib.error.HTTPError as error:
                if error.code != 429:
                    sys.exit(f"{url}: {error}")
                time.sleep(20 * (attempt + 1))
        else:
            sys.exit(f"{url}: too many requests")
        cache.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        time.sleep(3)
    return Image.open(path).convert("RGB")


def cut(photo, crop):
    """The square of `crop`, WORK pixels wide; outside the photo its edge is repeated."""
    left, top, side = crop
    width, height = photo.size
    x0, y0, s = round(left * width), round(top * height), round(side * width)
    pad = s
    edge = np.pad(np.asarray(photo), ((pad, pad), (pad, pad), (0, 0)), mode="edge")
    padded = Image.fromarray(edge)
    square = padded.crop((x0 + pad, y0 + pad, x0 + pad + s, y0 + pad + s))
    return square.resize((WORK, WORK), Image.LANCZOS)


def tint(square):
    """A black-and-white photo in the browns of skin, hair and cloth."""
    grey = ImageOps.autocontrast(square.convert("L"), cutoff=1)
    return ImageOps.colorize(grey, (30, 20, 18), (240, 220, 198), mid=(156, 116, 86))


def shape(size, parts, soft):
    """A mask of `size` with the ellipses `parts` (in hundredths of the side), blurred by `soft`."""
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)
    u = size / 100
    for x0, y0, x1, y1 in parts:
        draw.ellipse([x0 * u, y0 * u, x1 * u, y1 * u], fill=255)
    if soft:
        mask = mask.filter(ImageFilter.GaussianBlur(soft * u))
    return np.asarray(mask, dtype=float) / 255


# The head-and-shoulders outline nothing outside of which is kept, and the middle of the face.
OUTLINE = [(8, -6, 92, 92), (-20, 68, 120, 150)]
FACE = [(30, 22, 70, 76)]
LUMA = np.array([0.299, 0.587, 0.114])


def prepare(square, bw, session):
    """The person of `square` as (RGB values, coverage 0..1), both WORK pixels wide."""
    from rembg import remove

    alpha = np.asarray(remove(square, session=session).split()[3], dtype=float) / 255
    alpha = alpha * shape(WORK, OUTLINE, 2)
    if bw:
        square = tint(square)
    pixels = np.asarray(square, dtype=float)
    person = alpha > 0.5
    low, high = np.percentile((pixels @ LUMA)[person], [1, 99])
    pixels = ((pixels - low) / max(high - low, 1) * 255).clip(0, 255)
    face = (shape(WORK, FACE, 0) > 0.5) & person
    median = float(np.median((pixels @ LUMA)[face])) / 255
    gamma = np.log(FACE_BRIGHTNESS) / np.log(min(max(median, 0.05), 0.95))
    gamma = min(max(gamma, GAMMA_LIMITS[0]), GAMMA_LIMITS[1])
    pixels = 255 * (pixels / 255) ** gamma
    # The skin: the face's pixels of middle brightness (no hair, eyes, glasses or highlights).
    luma = pixels @ LUMA
    dark, bright = np.percentile(luma[face], [35, 90])
    skin = pixels[face & (luma >= dark) & (luma <= bright)].mean(0)
    wanted = np.array(SKIN, dtype=float)
    gain = (wanted / (wanted @ LUMA)) / (skin / (skin @ LUMA))
    pixels = (pixels * gain**SKIN_STRENGTH).clip(0, 255)
    image = Image.fromarray(pixels.round().astype(np.uint8))
    image = ImageEnhance.Color(image).enhance(SATURATION)
    image = image.filter(ImageFilter.MedianFilter(SMOOTH))
    return np.asarray(image, dtype=float), alpha


def largest_part(mask):
    """`mask` without everything that is not joined to its largest part."""
    best, seen = [], np.zeros_like(mask)
    for start in zip(*np.nonzero(mask)):
        if seen[start]:
            continue
        seen[start] = True
        part, stack = [], [start]
        while stack:
            y, x = stack.pop()
            part.append((y, x))
            for ny, nx in ((y - 1, x), (y + 1, x), (y, x - 1), (y, x + 1)):
                if 0 <= ny < mask.shape[0] and 0 <= nx < mask.shape[1] and mask[ny, nx] and not seen[ny, nx]:
                    seen[ny, nx] = True
                    stack.append((ny, nx))
        if len(part) > len(best):
            best = part
    out = np.zeros_like(mask)
    for y, x in best:
        out[y, x] = True
    return out


def scaled(pixels, alpha, size):
    """The person at `size`: (RGB values, mask of the person's pixels)."""
    small = Image.fromarray(pixels.round().astype(np.uint8)).resize((size, size), Image.LANCZOS)
    if size == SIZE:
        small = small.filter(ImageFilter.UnsharpMask(radius=1, percent=70, threshold=2))
    cover = Image.fromarray((alpha * 255).round().astype(np.uint8)).resize((size, size), Image.LANCZOS)
    return np.asarray(small, dtype=float), largest_part(np.asarray(cover) >= 128)


def portrait_colours(portraits):
    """PORTRAIT_COLOURS colours for the persons of `portraits`: a median cut of their pixels,
    as 8-bit values of 6-bit DAC values."""
    pixels = np.concatenate([rgb[mask] for rgb, mask in portraits])
    strip = Image.fromarray(pixels.round().clip(0, 255).astype(np.uint8)[None, :, :])
    cut = strip.quantize(colors=PORTRAIT_COLOURS, method=Image.MEDIANCUT, dither=Image.NONE)
    out = []
    for v in cut.getpalette()[: 3 * PORTRAIT_COLOURS]:
        out.append(((v >> 2) << 2) | (v >> 6))
    return out


def to_indices(rgb, mask, allowed, palette):
    """The palette entries of a portrait: the nearest allowed colour for the person's pixels,
    the background entry for the others."""
    rgb = rgb.clip(0, 255)
    colours = lab(np.array([palette[3 * i : 3 * i + 3] for i in allowed], dtype=float))
    distance = ((lab(rgb)[:, :, None, :] - colours[None, None, :, :]) ** 2).sum(-1)
    pale = (rgb.max(-1) - rgb.min(-1)) < RED_CHROMA
    reds = np.isin(allowed, ORIGINAL_REDS)
    distance[pale[:, :, None] & reds[None, None, :]] = np.inf
    indices = np.array(allowed, dtype=np.uint8)[distance.argmin(-1)]
    return np.where(mask, indices, BACKGROUND_INDEX).astype(np.uint8).tobytes()


def lab(rgb):
    """CIE Lab of sRGB values 0..255 (an array of shape (..., 3))."""
    c = np.asarray(rgb, dtype=float) / 255
    c = np.where(c > 0.04045, ((c + 0.055) / 1.055) ** 2.4, c / 12.92)
    m = np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]])
    xyz = c @ m.T / np.array([0.95047, 1.0, 1.08883])
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)


def scale2x(pixels, size):
    """The Scale2x (EPX) image of a square picture of `size` (docs/mod2026/fonts/README.md)."""

    def at(x, y):
        return pixels[min(max(y, 0), size - 1) * size + min(max(x, 0), size - 1)]

    out = bytearray(4 * size * size)
    for y in range(size):
        for x in range(size):
            e, b, d, f, h = at(x, y), at(x, y - 1), at(x - 1, y), at(x + 1, y), at(x, y + 1)
            block = [e, e, e, e]
            if b != h and d != f:
                block = [d if d == b else e, f if b == f else e, d if d == h else e, f if h == f else e]
            row = 2 * y * 2 * size + 2 * x
            out[row], out[row + 1] = block[0], block[1]
            out[row + 2 * size], out[row + 2 * size + 1] = block[2], block[3]
    return bytes(out)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--data", type=Path, default=os.environ.get("BMP_DATA"))
    parser.add_argument("--cache", type=Path, default=Path.home() / ".cache" / "bmp-portrait-photos")
    parser.add_argument("--preview", type=Path, help="also write an enlarged RGB sheet")
    args = parser.parse_args()
    if args.data is None:
        sys.exit("no data directory: pass --data or set BMP_DATA")
    width, height, original = read_vga(args.data / "PIC" / "0.VGA")
    if (width, height) != (ORIGINALS * PITCH - 1, SIZE):
        sys.exit(f"PIC/0.VGA is {width}x{height}: not the original's portrait sheet")
    dac = (args.data / "PIC" / "1.PAL").read_bytes()[: 32 * 3]
    palette = [(v << 2) | (v >> 4) for v in dac] + [0] * (3 * (MOD_FIRST - 32))
    palette += Image.open(CREST_PALETTE).getpalette()[3 * MOD_FIRST : 3 * PORTRAIT_FIRST]

    from rembg import new_session

    session = new_session(REMBG_MODEL)
    rows = sources()
    persons = [
        prepare(cut(fetch(slot, page, args.cache), crop), bw, session)
        for slot, page, crop, bw in rows
    ]
    sizes = {SIZE: [scaled(*p, SIZE) for p in persons], 2 * SIZE: [scaled(*p, 2 * SIZE) for p in persons]}
    palette += portrait_colours(sizes[2 * SIZE])
    allowed = sorted(set(original) - {0, BACKGROUND_INDEX})
    allowed += range(PORTRAIT_FIRST, PORTRAIT_FIRST + PORTRAIT_COLOURS)

    count = ORIGINALS + len(rows)
    low = Image.new("P", (count * PITCH - 1, SIZE), 0)
    high = Image.new("P", (2 * (count * PITCH - 1), 2 * SIZE), 0)
    for image in (low, high):
        image.putpalette(palette)
    # For the preview: the original's sheet, in the 2x sheet with its portraits as their
    # Scale2x images.
    whole = Image.frombytes("P", (width, height), original)
    low.paste(whole, (0, 0))
    high.paste(whole.resize((2 * width, 2 * height), Image.NEAREST), (0, 0))
    for i in range(ORIGINALS):
        face = bytes(
            original[y * width + i * PITCH + x] for y in range(SIZE) for x in range(SIZE)
        )
        high.paste(Image.frombytes("P", (2 * SIZE, 2 * SIZE), scale2x(face, SIZE)), (2 * i * PITCH, 0))
    for image, size in ((low, SIZE), (high, 2 * SIZE)):
        for k, (rgb, mask) in enumerate(sizes[size]):
            face = Image.frombytes("P", (size, size), to_indices(rgb, mask, allowed, palette))
            image.paste(face, ((ORIGINALS + k) * PITCH * size // SIZE, 0))
    (OUT / "hires").mkdir(parents=True, exist_ok=True)
    # Only the mod's portraits are written.
    own = ORIGINALS * PITCH
    low.crop((own, 0, low.width, SIZE)).save(OUT / "sheet.png", optimize=True)
    high.crop((2 * own, 0, high.width, 2 * SIZE)).save(OUT / "hires" / "sheet.png", optimize=True)
    print(f"{len(rows)} portraits: {OUT / 'sheet.png'}, {OUT / 'hires' / 'sheet.png'}")
    if args.preview:
        per_row = 10
        cell = 2 * PITCH
        lines = -(-count // per_row)
        sheet = Image.new("RGB", (per_row * cell * 2, lines * cell * 2 * 2), (40, 40, 40))
        big = high.convert("RGB").resize((high.width * 2, high.height * 2), Image.NEAREST)
        small = low.convert("RGB").resize((low.width * 4, low.height * 4), Image.NEAREST)
        for i in range(count):
            box = (i * cell * 2, 0, i * cell * 2 + 4 * SIZE, 4 * SIZE)
            x, y = (i % per_row) * cell * 2, (i // per_row) * cell * 4
            sheet.paste(big.crop(box), (x, y))
            sheet.paste(small.crop(box), (x, y + cell * 2))
        sheet.save(args.preview)


if __name__ == "__main__":
    main()
