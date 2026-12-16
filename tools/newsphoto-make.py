#!/usr/bin/env python3
"""Converts press photos into the Mod 2026 newspaper photos (PRD R47).

Usage: tools/newsphoto-make.py [--cache DIR] [--preview FILE]

Reads the table of docs/mod2026/photos/SOURCES.md and writes docs/mod2026/photos/<mood>/<n>.png
for each of its rows: `play` for a scene of the match, `joy` for cheering and `grief` for
dejected players. The photos come once, 500 pixels wide, from Wikimedia Commons into the cache
directory (default ~/.cache/bmp-newspaper-photos; they are never committed).

A picture is like the original's 30 photos (PIC/200.VGA to 229.VGA): at most 104x105 pixels in
16 greys. The tool cuts out the part of the row, scales it (Lanczos), stretches its levels,
brings it to a middle brightness and sharpens it a little. Nothing in a photo is changed
besides. The pixel values are the original's, the grey level with its four bits reversed, and
the palette of the PNG shows them as greys. Two runs write the same files.
Needs Pillow and NumPy.
"""
import argparse
import json
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

OUT = Path(__file__).resolve().parent.parent / "docs" / "mod2026" / "photos"
MOODS = ("play", "joy", "grief")
# The largest photo of the original, and the width the photos are fetched in.
WIDTH, HEIGHT, PHOTO_WIDTH = 104, 105, 500
# The part of the darkest and of the brightest pixels that become black and white (percent).
CUTOFF = 1.5
# The brightness a photo is brought towards (0..1), and the limits of the gamma that does it.
BRIGHTNESS, GAMMA_LIMITS = 0.58, (0.5, 1.15)
SHARPNESS = 0.7
REVERSED = [int(f"{i:04b}"[::-1], 2) for i in range(16)]
USER_AGENT = "bmp-remake-photo-convert/1.0"


def sources():
    """The rows of SOURCES.md: number, mood, page and crop."""
    rows = []
    for line in (OUT / "SOURCES.md").read_text(encoding="utf-8").splitlines():
        if re.match(r"\| \d+ \|", line):
            cells = [c.strip() for c in line.strip("|").split(" | ")]
            number, mood, page, crop = cells[0], cells[1], cells[2], cells[5]
            if mood not in MOODS:
                sys.exit(f"SOURCES.md: photo {number}: mood {mood}")
            rows.append((int(number), mood, page, [float(v) for v in crop.split()]))
    return rows


def get(url):
    for attempt in range(6):
        request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                return response.read()
        except urllib.error.HTTPError as error:
            if error.code != 429:
                sys.exit(f"{url}: {error}")
            time.sleep(20 * (attempt + 1))
    sys.exit(f"{url}: too many requests")


def fetch(page, cache):
    """The photo of `page`, PHOTO_WIDTH pixels wide, from the cache or from Commons."""
    name = urllib.parse.unquote(page.split("/wiki/", 1)[1])
    path = cache / (re.sub(r"\W+", "_", name) + ".jpg")
    if not path.exists():
        query = urllib.parse.urlencode(
            {
                "action": "query",
                "format": "json",
                "formatversion": 2,
                "titles": name,
                "prop": "imageinfo",
                "iiprop": "url",
                "iiurlwidth": PHOTO_WIDTH,
            }
        )
        answer = json.loads(get(f"https://commons.wikimedia.org/w/api.php?{query}"))
        data = get(answer["query"]["pages"][0]["imageinfo"][0]["thumburl"])
        cache.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        time.sleep(1)
    return Image.open(path).convert("L")


def convert(photo, crop):
    """The grey levels 0..15 of the part `crop` (left, top, width, height by width)."""
    left, top, part, shape = crop
    width, height = photo.size
    x, y = left * width, top * height
    w = min(part * width, width - x)
    h = min(w * shape, height - y)
    size = (WIDTH, round(WIDTH * h / w))
    if size[1] > HEIGHT:
        size = (round(HEIGHT * w / h), HEIGHT)
    box = tuple(round(v) for v in (x, y, x + w, y + h))
    grey = np.asarray(photo.crop(box).resize(size, Image.LANCZOS), dtype=float)
    low, high = np.percentile(grey, (CUTOFF, 100 - CUTOFF))
    grey = np.clip((grey - low) / (high - low), 0, 1)
    grey = grey ** np.clip(np.log(BRIGHTNESS) / np.log(grey.mean()), *GAMMA_LIMITS)
    soft = Image.fromarray((grey * 255).astype("uint8")).filter(ImageFilter.GaussianBlur(1))
    grey = np.clip(grey + SHARPNESS * (grey - np.asarray(soft, dtype=float) / 255), 0, 1)
    return np.round(grey * 15).astype("uint8")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--cache", type=Path, default=Path.home() / ".cache" / "bmp-newspaper-photos"
    )
    parser.add_argument("--preview", type=Path, help="write all photos into one picture")
    args = parser.parse_args()

    rows = sources()
    values = np.array(REVERSED, dtype="uint8")
    palette = [v for i in range(16) for v in [REVERSED[i] * 17] * 3]
    for mood in MOODS:
        (OUT / mood).mkdir(parents=True, exist_ok=True)
        for old in (OUT / mood).glob("*.png"):
            old.unlink()
    sheet = Image.new("L", (10 * 108, (len(rows) + 9) // 10 * 109), 70)
    for k, (number, mood, page, crop) in enumerate(rows):
        levels = convert(fetch(page, args.cache), crop)
        picture = Image.fromarray(values[levels], mode="P")
        picture.putpalette(palette)
        picture.save(OUT / mood / f"{number}.png", bits=8, optimize=True)
        sheet.paste(Image.fromarray(levels * 17), (k % 10 * 108 + 2, k // 10 * 109 + 2))
    if args.preview:
        sheet.resize((2 * sheet.width, 2 * sheet.height), Image.NEAREST).save(args.preview)
    print(f"{len(rows)} photos")


if __name__ == "__main__":
    main()
