#!/usr/bin/env python3
"""Makes 2x versions of the stadium and training camp pictures of a Mod 2026 data directory.

The pictures are the game's own artwork, so their 2x versions are not part of the repository:
this tool makes them on the player's machine from the player's data (docs/mod2026/PRD.md, R30).
It reads PIC/<n>.VGA and PIC/1.PAL, enlarges each picture with the Real-ESRGAN model (a neural
network that runs locally, on the processor), brings the result back to the picture's own
palette colours with error diffusion, and writes PIC2X/<n>.PNG: an 8-bit indexed PNG of the
game's palette indices, exactly twice as wide and high. The game's 2x display shows such a file
in place of the doubled picture; without it nothing changes.

Setup (once, about 300 MB with the model):

    python3 -m venv ~/.cache/bmp-upscale/venv
    ~/.cache/bmp-upscale/venv/bin/pip install torch torchvision \\
        --index-url https://download.pytorch.org/whl/cpu
    ~/.cache/bmp-upscale/venv/bin/pip install spandrel pillow numpy

Run:

    ~/.cache/bmp-upscale/venv/bin/python tools/upscale-pictures.py --data <mod data directory>

The model file RealESRGAN_x4plus.pth (64 MB, BSD 3-Clause, github.com/xinntao/Real-ESRGAN) is
downloaded on the first run into ~/.cache/bmp-upscale/ and checked against its SHA-256 sum;
--model takes a file already on disk. Delete the PIC2X directory to get the doubled pictures
back.
"""

import argparse
import hashlib
import os
import struct
import sys
import urllib.request
import zlib

MODEL_URL = 'https://github.com/xinntao/Real-ESRGAN/releases/download/v0.1.0/RealESRGAN_x4plus.pth'
MODEL_SHA256 = '4fa0d38905f75ac06eb49a7951b426670021be3018265fd191d2125df9d682f1'
CACHE = os.path.join(os.path.expanduser('~'), '.cache', 'bmp-upscale')
OUT_DIR = 'PIC2X'

# Pixels of context the model sees around a region, and the radius (in picture pixels) of the
# neighbourhood whose palette indices a 2x pixel may take.
CONTEXT = 8
NEIGHBOURHOOD = 2


def camp_regions():
    """The eight camp pictures inside the frames of PIC/5.VGA (x0, y0, x1, y1; end exclusive)."""
    return [(x, 39 * row + 2, x + 79, 39 * row + 36) for row in range(4) for x in (48, 132)]


# picture number -> (palette of PIC/1.PAL the screen shows it with, regions or None for all of
# it, whether index 0 is transparent). Outside the regions a picture stays doubled.
JOBS = {n: (0, None, False) for n in range(9, 21)}  # the stadium in its sizes and conditions
JOBS[40] = (0, None, True)  # floodlights and scoreboards, drawn over the stadium
JOBS[5] = (0, camp_regions(), False)  # the training camps


def read_vga(path):
    """Decodes a .VGA picture: width, height and its palette indices, row by row."""
    data = open(path, 'rb').read()
    width, height, packed = struct.unpack_from('<HHH', data)
    src = data[6:6 + packed]
    out = bytearray()
    i = 0
    while True:
        c = src[i]
        i += 1
        if c == 0x80:
            break
        if c < 0x80:
            out += src[i:i + c + 1]
            i += c + 1
        else:
            out += bytes([src[i]]) * ((c & 0x7F) + 1)
            i += 1
    if len(out) != width * height:
        raise ValueError(f'{path}: {len(out)} pixels for {width}x{height}')
    return width, height, bytes(out)


def read_palette(path, slot):
    """Palette `slot` of PIC/1.PAL as 256 RGB triples of 8 bits."""
    data = open(path, 'rb').read()
    if len(data) != 3 * 768:
        raise ValueError(f'{path}: {len(data)} bytes, not three palettes')
    six = data[768 * slot:768 * (slot + 1)]
    return [tuple(((v & 0x3F) << 2) | ((v & 0x3F) >> 4) for v in six[3 * i:3 * i + 3])
            for i in range(256)]


def write_indexed_png(path, width, height, pixels, palette):
    def chunk(kind, body):
        return (struct.pack('>I', len(body)) + kind + body
                + struct.pack('>I', zlib.crc32(kind + body) & 0xFFFFFFFF))

    rows = b''.join(b'\0' + pixels[y * width:(y + 1) * width] for y in range(height))
    plte = b''.join(bytes(c) for c in palette)
    with open(path, 'wb') as f:
        f.write(b'\x89PNG\r\n\x1a\n')
        f.write(chunk(b'IHDR', struct.pack('>IIBBBBB', width, height, 8, 3, 0, 0, 0)))
        f.write(chunk(b'PLTE', plte))
        f.write(chunk(b'IDAT', zlib.compress(rows, 9)))
        f.write(chunk(b'IEND', b''))


def model_file(given):
    if given:
        return given
    path = os.path.join(CACHE, os.path.basename(MODEL_URL))
    if not os.path.isfile(path):
        os.makedirs(CACHE, exist_ok=True)
        print(f'downloading {MODEL_URL}', flush=True)
        urllib.request.urlretrieve(MODEL_URL, path + '.part')
        os.replace(path + '.part', path)
    digest = hashlib.sha256(open(path, 'rb').read()).hexdigest()
    if digest != MODEL_SHA256:
        raise SystemExit(f'{path}: SHA-256 {digest}, expected {MODEL_SHA256}')
    return path


class Upscaler:
    """The model, enlarging an RGB array (floats 0..1, h x w x 3) to twice its size."""

    def __init__(self, path):
        import torch
        from spandrel import ModelLoader

        self.torch = torch
        torch.manual_seed(0)
        torch.set_num_threads(max(1, (os.cpu_count() or 2) // 2))
        self.model = ModelLoader().load_from_file(path).eval()

    def twice(self, rgb):
        import numpy as np
        from PIL import Image

        torch = self.torch
        x = torch.from_numpy(rgb.astype(np.float32)).permute(2, 0, 1)[None]
        with torch.no_grad():
            y = self.model(x)
        y = y[0].clamp(0, 1).permute(1, 2, 0).numpy()
        big = Image.fromarray((y * 255 + 0.5).astype(np.uint8))
        h, w, _ = rgb.shape
        if big.size != (2 * w, 2 * h):
            big = big.resize((2 * w, 2 * h), Image.LANCZOS)
        return np.asarray(big).astype(np.float32)


def weighted(rgb):
    """A rough perceptual weighting of RGB distances."""
    return (0.55 * rgb[0], 0.85 * rgb[1], 0.40 * rgb[2])


def upscale_region(up, indices, width, height, palette, region, transparent, out):
    """Fills `out` (2x indices) inside `region` from the enlarged picture."""
    import numpy as np

    x0, y0, x1, y1 = region
    # The picture with context around the region, edges repeated at the picture's borders.
    xs = [min(max(x, 0), width - 1) for x in range(x0 - CONTEXT, x1 + CONTEXT)]
    ys = [min(max(y, 0), height - 1) for y in range(y0 - CONTEXT, y1 + CONTEXT)]
    rgb = np.array([[palette[indices[y * width + x]] for x in xs] for y in ys],
                   dtype=np.float32) / 255
    big = up.twice(rgb)[2 * CONTEXT:-2 * CONTEXT or None, 2 * CONTEXT:-2 * CONTEXT or None]
    pal = [weighted(c) for c in palette]
    w2 = 2 * (x1 - x0)
    err = [[(0.0, 0.0, 0.0)] * (w2 + 2) for _ in range(2)]
    for yy in range(2 * (y1 - y0)):
        y = y0 + yy // 2
        cur, nxt = err[yy % 2], err[(yy + 1) % 2]
        for i in range(w2 + 2):
            nxt[i] = (0.0, 0.0, 0.0)
        # Serpentine error diffusion: every other row runs right to left.
        order = range(w2) if yy % 2 == 0 else range(w2 - 1, -1, -1)
        step = 1 if yy % 2 == 0 else -1
        for xx in order:
            x = x0 + xx // 2
            own = indices[y * width + x]
            at = (2 * y + yy % 2) * 2 * width + 2 * x + xx % 2
            if transparent and own == 0:
                out[at] = 0
                continue
            # The palette indices of the neighbourhood: nothing else may appear here.
            near = set()
            for ny in range(max(y - NEIGHBOURHOOD, 0), min(y + NEIGHBOURHOOD, height - 1) + 1):
                row = ny * width
                for nx in range(max(x - NEIGHBOURHOOD, 0), min(x + NEIGHBOURHOOD, width - 1) + 1):
                    near.add(indices[row + nx])
            if transparent:
                near.discard(0)
            e = cur[xx + 1]
            want = weighted(big[yy, xx])
            want = (want[0] + e[0], want[1] + e[1], want[2] + e[2])
            best, best_d = own, None
            for i in near:
                c = pal[i]
                d = (c[0] - want[0]) ** 2 + (c[1] - want[1]) ** 2 + (c[2] - want[2]) ** 2
                if best_d is None or d < best_d:
                    best, best_d = i, d
            out[at] = best
            c = pal[best]
            # Three quarters of the error go on: the rest would only add noise.
            d = tuple(max(-48.0, min(48.0, 0.75 * (want[k] - c[k]))) for k in range(3))

            def add(row, i, share):
                p = row[i]
                row[i] = (p[0] + d[0] * share, p[1] + d[1] * share, p[2] + d[2] * share)

            add(cur, xx + 1 + step, 7 / 16)
            add(nxt, xx + 1 - step, 3 / 16)
            add(nxt, xx + 1, 5 / 16)
            add(nxt, xx + 1 + step, 1 / 16)


def upscale_picture(up, data, n):
    slot, regions, transparent = JOBS[n]
    width, height, indices = read_vga(os.path.join(data, 'PIC', f'{n}.VGA'))
    palette = read_palette(os.path.join(data, 'PIC', '1.PAL'), slot)
    out = bytearray(4 * width * height)
    for y in range(2 * height):
        row = indices[(y // 2) * width:(y // 2 + 1) * width]
        out[y * 2 * width:(y + 1) * 2 * width] = bytes(v for v in row for _ in (0, 1))
    for region in regions or [(0, 0, width, height)]:
        upscale_region(up, indices, width, height, palette, region, transparent, out)
    target = os.path.join(data, OUT_DIR)
    os.makedirs(target, exist_ok=True)
    path = os.path.join(target, f'{n}.PNG')
    write_indexed_png(path, 2 * width, 2 * height, bytes(out), palette)
    return path


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--data', required=True, help='the Mod 2026 data directory')
    parser.add_argument('--model', help='RealESRGAN_x4plus.pth, when it is already on disk')
    parser.add_argument('--only', help='picture numbers, comma separated (default: all)')
    args = parser.parse_args()
    if not os.path.isfile(os.path.join(args.data, 'MOD2026.DAT')):
        raise SystemExit(f'{args.data}: no Mod 2026 data directory')
    wanted = [int(n) for n in args.only.split(',')] if args.only else sorted(JOBS)
    unknown = [n for n in wanted if n not in JOBS]
    if unknown:
        raise SystemExit(f'no job for picture {unknown[0]}; known: {sorted(JOBS)}')
    try:
        up = Upscaler(model_file(args.model))
    except ImportError as e:
        raise SystemExit(f'{e}; see the setup at the top of {sys.argv[0]}')
    for n in wanted:
        print(upscale_picture(up, args.data, n), flush=True)


if __name__ == '__main__':
    main()
