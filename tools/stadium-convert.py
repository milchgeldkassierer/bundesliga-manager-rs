#!/usr/bin/env python3
"""Packs the layers of tools/stadium-render.py into the sheets of docs/mod2026/stadium/.

Usage: tools/stadium-convert.py <layer-dir> <out-dir>

Writes <time>-<kind>.png (cells of 138x81) and hires/<time>-<kind>.png (276x162) for the times
day and night and the kinds base, board and stall, by night light too. Row of a cell: 3 * size + roof; column: the
look, in the other sheets 3 * look + level - 1. The pixels are palette entries of the
game from COLOUR_FIRST on: FIXED colours chosen from the layers of that time, then RAMP shades
each of the club's first colour, its second one and of a standing terrace (in the sheet's
palette as greys: 255 is the full colour). Entry 0 is transparent in the sheets other than base.

blocks.png has a cell per size (row) and roof (column) with the pixels of the blocks of seats:
the share of standing places, 1..255 of 255, from which on the block is a standing terrace. The
blocks take their turns by the part of the visible seats they cover, so that the terraces cover
the share of the standing places. 0 is no block.
"""

import json
import sys
from multiprocessing import Pool
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

SIZE = (138, 81)
COLOUR_FIRST, FIXED, RAMP = 188, 40, 8
# Of the fixed colours, those chosen from the score boards alone, so that they stay bright.
BOARD_COLOURS = 8
# And those chosen from the pitch alone: turf without dithering looks clean.
PITCH_COLOURS = 9
# A part of the 2x picture that shows nothing but the pitch, at every size: x, y, width, height.
PITCH = (105, 80, 80, 24)
SIZES, ROOFS, LOOKS, LEVELS = 4, 3, 3, 3
DITHER = 0.45
# The sRGB value of the seats' albedo (SEAT_GREY = 0.5 of the render script): a seat in full
# light has it, and shows the club's colour as it is.
SEAT_VALUE = 0.735
SHADES = np.linspace(0.12, 1.0, RAMP)


def dac(values):
    """8-bit values as the 6-bit DAC shows them."""
    six = np.clip(np.round(np.asarray(values) / 255 * 63), 0, 63).astype(np.uint8)
    return (six << 2) | (six >> 4)


def planes(path, size):
    img = np.asarray(Image.open(path).convert("RGBA"), dtype=np.float32) / 255
    img[..., :3] *= img[..., 3:]
    return np.stack([np.asarray(Image.fromarray(img[..., i]).resize(size, Image.LANCZOS)) for i in range(4)], axis=2)


def reduced(path, size):
    """The layer at `size`: RGB floats, the opaque mask, the club colour (-1, 0, 1) of a pixel."""
    small = planes(path, size)
    solid = small[..., 3] > 0.45
    rgb = np.where(solid[..., None], small[..., :3] / np.maximum(small[..., 3:], 1e-3), 0)
    rgb = np.clip(rgb * 255, 0, 255).astype(np.uint8)
    club = np.full(solid.shape, -1)
    if "-base-" in path.stem:
        rgb = np.asarray(Image.fromarray(rgb).filter(ImageFilter.UnsharpMask(0.8, 70, 0)))
        share = planes(path.with_stem(path.stem.replace("base", "seat")), size)[..., :2]
        club = np.where(share.max(2) > 0.42, share.argmax(2), -1)
    return rgb.astype(np.float32), solid, club


def palette(samples, count, levelling):
    """`count` colours for `samples`: k-means from a median cut. With `levelling` (0 to 1) a
    colour counts less than its share, so that small parts of the pictures get theirs too."""
    _, index, shares = np.unique((samples // 8).astype(int), axis=0, return_inverse=True, return_counts=True)
    chance = 1.0 / shares[index.ravel()] ** levelling
    rng = np.random.default_rng(2)
    samples = samples[rng.choice(len(samples), 60000, p=chance / chance.sum())]
    strip = Image.fromarray(samples.astype(np.uint8)[None])
    start = strip.quantize(count, Image.Quantize.MEDIANCUT).getpalette()[: 3 * count]
    centres = np.array(start, dtype=np.float32).reshape(-1, 3)
    for _ in range(25):
        nearest = np.argmin(((samples[:, None] - centres[None]) ** 2).sum(2), axis=1)
        for k in range(len(centres)):
            if (nearest == k).any():
                centres[k] = samples[nearest == k].mean(0)
    return dac(centres)


def indexed(layer, colours, dither):
    """The palette entries of a layer by serpentine error diffusion; 0 where it is clear."""
    rgb, solid, club = layer
    h, w, _ = rgb.shape
    work = rgb.copy()
    seats = club >= 0
    work[seats] = np.clip(rgb[seats].mean(1) / SEAT_VALUE, 0, 255)[:, None]
    result = np.zeros((h, w), dtype=np.uint8)
    table = colours.astype(np.float32)
    ramp = np.repeat(SHADES[:, None] * 255, 3, axis=1)
    for y, x in ((y, x) for y in range(h) for x in np.flatnonzero(solid[y])[:: -1 if y % 2 else 1]):
        kind = club[y, x]
        choice = table if kind < 0 else ramp
        k = int(np.argmin(((choice - work[y, x]) ** 2).sum(1)))
        result[y, x] = COLOUR_FIRST + k + (0 if kind < 0 else FIXED + RAMP * kind)
        if kind < 0 and FIXED - BOARD_COLOURS - PITCH_COLOURS <= k < FIXED - BOARD_COLOURS:
            continue
        error = np.clip(work[y, x] - choice[k], -40, 40) * dither
        step = -1 if y % 2 else 1
        for dx, dy, share in ((step, 0, 7), (-step, 1, 3), (0, 1, 5), (step, 1, 1)):
            if 0 <= x + dx < w and y + dy < h and (club[y + dy, x + dx] < 0) == (kind < 0):
                work[y + dy, x + dx] += error * share / 16
    return result


def cell(name):
    """(kind, row, column) of a layer name."""
    _, kind, size, roof, look, *level = name.split("-")
    column = int(look) if kind == "base" else LEVELS * int(look) + int(level[0]) - 1
    return kind, ROOFS * int(size) + int(roof), column


def load(path):
    return reduced(path, (2 * SIZE[0], 2 * SIZE[1])), reduced(path, SIZE)


def block_numbers(path, size):
    """The block of seats each pixel at `size` shows most of, 0 for none."""
    layer = np.asarray(Image.open(path).convert("RGB"))
    scale = layer.shape[1] // size[0]
    tiles = layer.reshape(size[1], scale, size[0], scale, 3).swapaxes(1, 2).reshape(size[1], size[0], -1, 3)
    # Only whole samples: the others mix the numbers of two blocks.
    whole = tiles[..., :2].max(-1) > 250
    result = np.zeros((size[1], size[0]), dtype=np.int32)
    for y, x in zip(*np.nonzero(whole.any(-1))):
        result[y, x] = np.bincount(tiles[y, x][whole[y, x], 2]).argmax()
    # A pixel with mixed samples alone belongs to the block next to it.
    mixed = (tiles[..., :2].max(-1) > 20).any(-1) & ~whole.any(-1)
    known = result.copy()
    for y, x in zip(*np.nonzero(mixed)):
        near = known[max(y - 1, 0) : y + 2, max(x - 1, 0) : x + 2]
        if near.any():
            result[y, x] = np.bincount(near[near > 0]).argmax()
    return result


def standing_turns(numbers, turns):
    """Per block number the share of standing places (1..255) that makes it a terrace."""
    table = np.zeros(256, dtype=np.uint8)
    visible = np.bincount(numbers.ravel(), minlength=256)
    visible[0] = 0
    done, total = 0, max(visible.sum(), 1)
    for number in sorted(turns, key=turns.get):
        table[number] = np.clip(round(255 * (done + visible[number] / 2) / total), 1, 255)
        done += visible[number]
    return table


def write_blocks(source, target):
    for_size = {1: np.zeros((SIZES * SIZE[1], ROOFS * SIZE[0]), np.uint8)}
    for_size[2] = np.zeros((2 * SIZES * SIZE[1], 2 * ROOFS * SIZE[0]), np.uint8)
    for size in range(SIZES):
        turns = {int(k): v for k, v in json.load(open(source / f"blocks-{size}.json")).items()}
        for roof in range(ROOFS):
            path = source / f"day-seat-{size}-{roof}-{LOOKS - 1}.png"
            numbers = {scale: block_numbers(path, (scale * SIZE[0], scale * SIZE[1])) for scale in (1, 2)}
            table = standing_turns(numbers[2], turns)
            for scale, sheet in for_size.items():
                w, h = scale * SIZE[0], scale * SIZE[1]
                sheet[size * h : (size + 1) * h, roof * w : (roof + 1) * w] = table[numbers[scale]]
    for scale, sheet in for_size.items():
        img = Image.fromarray(sheet, "P")
        img.putpalette(np.repeat(np.arange(256, dtype=np.uint8), 3).tobytes())
        img.save((target / "hires" if scale == 2 else target) / "blocks.png", optimize=True)


def convert(job):
    return indexed(*job)


def main():
    source, target = Path(sys.argv[1]), Path(sys.argv[2])
    (target / "hires").mkdir(parents=True, exist_ok=True)
    write_blocks(source, target)
    rng = np.random.default_rng(1)
    with Pool() as pool:
        for time in ("day", "night"):
            paths = [p for p in sorted(source.glob(f"{time}-*.png")) if "-seat-" not in p.stem and "day-light-" not in p.stem]
            layers = pool.map(load, paths)
            samples = {"rest": [], "pitch": [], "board": []}
            for path, ((rgb, solid, club), _) in zip(paths, layers):
                pixels = rgb[solid & (club < 0)]
                if len(pixels):
                    count = 1500 if "-base-" in path.stem else 250
                    kind = "board" if "-board-" in path.stem else "rest"
                    samples[kind].append(pixels[rng.integers(0, len(pixels), count)])
                if "-base-" in path.stem:
                    x, y, w, h = PITCH
                    samples["pitch"].append(rgb[y : y + h, x : x + w][club[y : y + h, x : x + w] < 0])
            colours = np.concatenate(
                [
                    palette(np.concatenate(samples[kind]), count, levelling)
                    for kind, count, levelling in (
                        ("rest", FIXED - PITCH_COLOURS - BOARD_COLOURS, 0.25),
                        ("pitch", PITCH_COLOURS, 0),
                        ("board", BOARD_COLOURS, 0.5),
                    )
                ]
            )
            full = np.zeros((256, 3), dtype=np.uint8)
            greys = np.repeat(np.round(SHADES * 255).astype(np.uint8)[:, None], 3, axis=1)
            full[COLOUR_FIRST : COLOUR_FIRST + FIXED + 3 * RAMP] = np.concatenate([colours, greys, greys, greys])
            for scale, folder in ((2, target / "hires"), (1, target)):
                w, h = scale * SIZE[0], scale * SIZE[1]
                cells = pool.map(convert, [
                    (layer[2 - scale], colours, DITHER if "-base-" in path.stem else 0)
                    for path, layer in zip(paths, layers)
                ])
                sheets = {
                    kind: np.zeros((h * SIZES * ROOFS, w * LOOKS * (1 if kind == "base" else LEVELS)), np.uint8)
                    for kind in ("base", "board", "stall", *["light"] * (time == "night"))
                }
                for path, pixels in zip(paths, cells):
                    kind, row, column = cell(path.stem)
                    sheets[kind][row * h : (row + 1) * h, column * w : (column + 1) * w] = pixels
                for kind, pixels in sheets.items():
                    img = Image.fromarray(pixels, "P")
                    img.putpalette(full.tobytes())
                    img.save(folder / f"{time}-{kind}.png", optimize=True)
            print(f"{time}: {len(paths)} layers")


if __name__ == "__main__":
    main()
