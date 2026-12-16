"""Renders the Mod 2026 stadium preview with Blender (Cycles), one picture per layer.

Usage: blender -b --factory-startup --python tools/stadium-render.py -- <out-dir> [filter ...]

The scene is built by this script alone: no outside models, textures or pictures. A layer is
written as <name>.png at four times the size of the 2x display's picture:
  <time>-base-<size>-<roof>-<look>          the stadium and its surroundings, the seats in grey
  <time>-seat-<size>-<roof>-<look>          what has the club's colours: red the first one,
                                            green the second one;
                                            blue the number of the block of seats (0: none),
                                            whose turn to be a standing terrace is written to
                                            blocks-<size>.json
  <time>-light-<size>-<roof>-<look>-<level> the floodlights alone, transparent elsewhere
  <time>-board-<size>-<roof>-<look>-<level> the score board alone, transparent elsewhere
  <time>-stall-<size>-<roof>-<look>-<level> the stalls round the stadium, transparent elsewhere;
                                            the level is the comfort
time day or night (by night alone with floodlights: the program shows a stadium that has them by night), size 0..3 (up to 14 000, 34 000, 54 000 places, more), roof 0..2 (none, a
part, all stands), look 0..2 (run-down, used, new), level 1..3. The score
board stands on the right stand behind the goal, which has no roof until all stands have one; then it hangs
below the front edge of the roof. The floodlights stand in the four corners; the roof of the
largest stadium carries them once it covers all stands. A filter is a prefix of layer names.
tools/stadium-convert.py turns the layers into the sheets the program embeds.
"""

import json
import math
import random
import sys

import bpy
from mathutils import Vector

WIDTH, HEIGHT = 1104, 648
PITCH_X, PITCH_Y = 52.5, 34.0
# Metres the picture is wide, per size: the camera steps back a little as the ground grows.
VIEW = [204, 228, 286, 332]
# How far the stadium is moved up in the picture, per size, in pixels of the 2x picture: the
# head of the far right floodlight just fits into it.
RAISED = [10, 10, 7, 7]
# Metres of paving round the stadium, per size.
MARGIN = [5, 9, 14, 16]
# The turn of a score board in the corner, and of one on the right stand, behind the goal.
CORNER = math.radians(45)
SIDE = math.radians(90)
# The albedo of the seats in the base layers: tools/stadium-convert.py divides by it.
SEAT_GREY = 0.5
AZIMUTH, ELEVATION = math.radians(24), math.radians(43)

args = sys.argv[sys.argv.index("--") + 1 :]
out, filters = args[0], args[1:]


# ----- materials --------------------------------------------------------------------------


def material(name, build):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    bsdf = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    build(nt, bsdf)
    return m


def plain(name, rgb, rough=0.7, metal=0.0, emit=0.0):
    def build(_nt, b):
        b.inputs["Base Color"].default_value = (*rgb, 1)
        b.inputs["Roughness"].default_value = rough
        b.inputs["Metallic"].default_value = metal
        if emit:
            b.inputs["Emission Color"].default_value = (*rgb, 1)
            b.inputs["Emission Strength"].default_value = emit

    return material(name, build)


def math_node(nt, op, a, b=None, clamp=False):
    n = nt.nodes.new("ShaderNodeMath")
    n.operation = op
    n.use_clamp = clamp
    for i, v in enumerate((a, b)):
        if v is None:
            continue
        if isinstance(v, (int, float)):
            n.inputs[i].default_value = v
        else:
            nt.links.new(v, n.inputs[i])
    return n.outputs[0]


def mix(nt, fac, a, b):
    n = nt.nodes.new("ShaderNodeMix")
    n.data_type = "RGBA"
    sockets = [s for s in n.inputs if s.enabled]
    for s, v in zip(sockets, (fac, a, b)):
        if isinstance(v, (int, float)):
            s.default_value = v
        elif isinstance(v, tuple):
            s.default_value = (*v, 1)
        else:
            nt.links.new(v, s)
    return next(s for s in n.outputs if s.enabled)


def noise(nt, scale, detail=3.0, coords="Object", seed=0):
    tc = nt.nodes.new("ShaderNodeTexCoord")
    n = nt.nodes.new("ShaderNodeTexNoise")
    if seed:
        n.noise_dimensions = "4D"
        n.inputs["W"].default_value = seed
    n.inputs["Scale"].default_value = scale
    n.inputs["Detail"].default_value = detail
    nt.links.new(tc.outputs[coords], n.inputs["Vector"])
    return n.outputs[0]


def step(nt, value, edge, soft=0.04):
    """0 below `edge`, 1 above, over the width `soft`."""
    return math_node(nt, "MULTIPLY", math_node(nt, "SUBTRACT", value, edge), 1 / soft, True)


DIRT = (0.17, 0.155, 0.125)


def weathered(name, rgb, dirt_rgb, look, rough=0.8, metal=0.0):
    """A surface that gets stains of `dirt_rgb` the worse its look is."""

    def build(nt, b):
        # Soft patches of dirt, no hard spots.
        stain = step(nt, noise(nt, 0.07, 2), [0.36, 0.48, 2.0][look], 0.3)
        stain = math_node(nt, "MULTIPLY", stain, [0.42, 0.25, 0][look])
        nt.links.new(mix(nt, stain, rgb, dirt_rgb), b.inputs["Base Color"])
        b.inputs["Roughness"].default_value = rough
        b.inputs["Metallic"].default_value = metal

    return material(name, build)


# Metres along a stand from one aisle to the next: a block of seats.
BLOCK = 13.0


def seats(name, channel, look, first_block):
    """Rows of grey seats from the stand's UV map (metres along the stand, metres up the
    rows). `channel` is the seats' colour in the seat layer, `first_block` the number of the
    stand's first block."""

    def build(nt, b):
        uv = nt.nodes.new("ShaderNodeUVMap")
        sep = nt.nodes.new("ShaderNodeSeparateXYZ")
        nt.links.new(uv.outputs[0], sep.inputs[0])
        u, v = sep.outputs[0], sep.outputs[1]
        row = math_node(nt, "FRACT", math_node(nt, "DIVIDE", v, 1.7))
        col = mix(nt, step(nt, row, 0.62), (SEAT_GREY,) * 3, (0.45 * SEAT_GREY,) * 3)
        mask = channel
        if look == 0:
            # Dirt on the rows.
            dirt = math_node(nt, "MULTIPLY", step(nt, noise(nt, 0.07, 2), 0.36, 0.3), 0.4)
            col = mix(nt, dirt, col, (0.16, 0.15, 0.13))
        aisle = step(nt, math_node(nt, "FRACT", math_node(nt, "DIVIDE", u, BLOCK)), 0.90, 0.02)
        concrete = [(0.33, 0.32, 0.29), (0.42, 0.42, 0.41), (0.55, 0.56, 0.57)][look]
        col = mix(nt, aisle, col, concrete)
        mask = mix(nt, aisle, mask, (0, 0, 0))
        nt.links.new(col, b.inputs["Base Color"])
        b.inputs["Roughness"].default_value = 0.9
        glow = nt.nodes.new("ShaderNodeEmission")
        glow.name = "seat-mask"
        number = math_node(nt, "ADD", math_node(nt, "FLOOR", math_node(nt, "DIVIDE", u, BLOCK)), first_block)
        parts = nt.nodes.new("ShaderNodeSeparateColor")
        nt.links.new(mask, parts.inputs[0])
        joined = nt.nodes.new("ShaderNodeCombineColor")
        nt.links.new(parts.outputs[0], joined.inputs[0])
        nt.links.new(parts.outputs[1], joined.inputs[1])
        nt.links.new(math_node(nt, "DIVIDE", number, 255), joined.inputs[2])
        nt.links.new(joined.outputs[0], glow.inputs[0])

    return material(name, build)


def show_seat_mask(scene):
    """Turns the scene into its seat layer: the seats glow in their channel, all else is
    black; glass is not there."""
    for m in bpy.data.materials:
        nt = m.node_tree
        if nt is None:
            continue
        target = next(n for n in nt.nodes if n.type == "OUTPUT_MATERIAL").inputs[0]
        glow = nt.nodes.get("seat-mask")  # None: the surface has a colour of its own
        if glow is None:
            glow = nt.nodes.new("ShaderNodeEmission")
            glow.inputs[0].default_value = (0, 0, 0, 1)
        # Seats behind the glass of a roof are seats.
        if next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED").inputs["Alpha"].default_value < 1:
            glow = nt.nodes.new("ShaderNodeBsdfTransparent")
        nt.links.new(glow.outputs[0], target)
    scene.view_settings.view_transform = "Raw"
    scene.view_settings.exposure = 0
    scene.render.dither_intensity = 0
    scene.cycles.use_denoising = False
    scene.cycles.samples = 32


def turf(look, size):
    def build(nt, b):
        tc = nt.nodes.new("ShaderNodeTexCoord")
        sep = nt.nodes.new("ShaderNodeSeparateXYZ")
        nt.links.new(tc.outputs["Object"], sep.inputs[0])
        x, y = sep.outputs[0], sep.outputs[1]
        stripe = math_node(nt, "FRACT", math_node(nt, "DIVIDE", math_node(nt, "ADD", x, 105), 10.5))
        light = [(0.17, 0.21, 0.05), (0.12, 0.27, 0.04), (0.10, 0.34, 0.035)][look]
        dark = [(0.14, 0.18, 0.045), (0.085, 0.205, 0.03), (0.055, 0.22, 0.02)][look]
        col = mix(nt, step(nt, stripe, 0.5, 0.01), light, dark)
        if look == 1:
            # Bad patches, at other places in every stadium: where play wears the turf most
            # (the goal mouths, the middle) and some by chance. Each wears the turf to another
            # degree, and the noise gives them ragged edges: pale, thin, and bare in places.
            rng = random.Random(40 + size)
            spots = [
                (-46, rng.uniform(-3, 3), rng.uniform(6, 10), rng.uniform(6, 11), rng.uniform(0.6, 1.0)),
                (45, rng.uniform(-3, 3), rng.uniform(6, 10), rng.uniform(6, 11), rng.uniform(0.5, 0.95)),
                (rng.uniform(-5, 5), rng.uniform(-5, 5), rng.uniform(9, 16), rng.uniform(6, 9), rng.uniform(0.45, 0.8)),
            ]
            for _ in range(6):
                wide = rng.uniform(3, 12)
                spots.append(
                    (rng.uniform(-42, 42), rng.uniform(-27, 27), wide, wide * rng.uniform(0.4, 0.9), rng.uniform(0.35, 0.95))
                )
            wear = 0.0
            for px, py, rx, ry, strength in spots:
                turn = rng.uniform(-0.9, 0.9)
                c, s = math.cos(turn), math.sin(turn)
                ox = math_node(nt, "SUBTRACT", x, px)
                oy = math_node(nt, "SUBTRACT", y, py)
                dx = math_node(nt, "ADD", math_node(nt, "MULTIPLY", ox, c / rx), math_node(nt, "MULTIPLY", oy, s / rx))
                dy = math_node(nt, "SUBTRACT", math_node(nt, "MULTIPLY", oy, c / ry), math_node(nt, "MULTIPLY", ox, s / ry))
                far = math_node(nt, "SQRT", math_node(nt, "ADD", math_node(nt, "MULTIPLY", dx, dx), math_node(nt, "MULTIPLY", dy, dy)))
                near = math_node(nt, "SUBTRACT", 1.5, far, True)
                wear = math_node(nt, "MAXIMUM", wear, math_node(nt, "MULTIPLY", near, strength))
            rough = math_node(nt, "SUBTRACT", noise(nt, 0.16, 6, seed=7 * size + 3), 0.5)
            wear = math_node(nt, "ADD", wear, math_node(nt, "MULTIPLY", rough, 2.6))
            col = mix(nt, math_node(nt, "MULTIPLY", step(nt, wear, 0.1, 0.6), 0.8), col, (0.17, 0.27, 0.05))
            col = mix(nt, step(nt, wear, 0.62, 0.35), col, (0.205, 0.225, 0.07))
            col = mix(nt, step(nt, wear, 1.05, 0.2), col, (0.20, 0.155, 0.07))
        if look == 0:
            # Worn turf: the goal mouths, the middle and the axis between them.
            ax = math_node(nt, "ABSOLUTE", x)
            ay = math_node(nt, "ABSOLUTE", y)
            axis = math_node(nt, "SUBTRACT", 1.0, math_node(nt, "DIVIDE", ay, 30), True)
            goal = math_node(nt, "SUBTRACT", math_node(nt, "DIVIDE", ax, 45), 0.35, True)
            middle = math_node(nt, "SUBTRACT", 1.0, math_node(nt, "DIVIDE", ax, 20), True)
            where = math_node(nt, "MULTIPLY", axis, math_node(nt, "MAXIMUM", goal, middle))
            mud = math_node(nt, "ADD", math_node(nt, "MULTIPLY", where, 0.42), noise(nt, 0.22, 6))
            col = mix(nt, step(nt, mud, 0.60, 0.1), col, (0.20, 0.125, 0.05))
        nt.links.new(col, b.inputs["Base Color"])
        b.inputs["Roughness"].default_value = 0.95

    return material("turf", build)


def ground_material(size):
    def build(nt, b):
        n = noise(nt, 0.03, 5)
        col = mix(nt, step(nt, n, 0.5, 0.25), (0.075, 0.14, 0.03), (0.11, 0.18, 0.045))
        nt.links.new(col, b.inputs["Base Color"])
        b.inputs["Roughness"].default_value = 1.0

    return material("ground", build)


# ----- geometry ---------------------------------------------------------------------------


def mesh(name, verts, faces, mat, uvs=None, smooth=False):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    if uvs:
        layer = me.uv_layers.new(name="UVMap")
        for poly in me.polygons:
            for li, vi in zip(poly.loop_indices, poly.vertices):
                layer.data[li].uv = uvs[vi]
    me.materials.append(mat)
    for p in me.polygons:
        p.use_smooth = smooth
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def box(name, centre, dims, mat, rot=0.0):
    (cx, cy, cz), (dx, dy, dz) = centre, (d / 2 for d in dims)
    c, s = math.cos(rot), math.sin(rot)
    verts = [
        (cx + c * x - s * y, cy + s * x + c * y, cz + z)
        for z in (-dz, dz)
        for x, y in ((-dx, -dy), (dx, -dy), (dx, dy), (-dx, dy))
    ]
    faces = [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
    return mesh(name, verts, faces, mat)


def beam(name, a, b, r, mat, sides=6):
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    side = d.cross(Vector((0, 0, 1)) if abs(d.z) < 0.9 else Vector((1, 0, 0))).normalized()
    up = d.cross(side)
    ring = [2 * math.pi * i / sides for i in range(sides)]
    verts = [tuple(p + r * (math.cos(t) * side + math.sin(t) * up)) for p in (a, b) for t in ring]
    faces = [(i, (i + 1) % sides, sides + (i + 1) % sides, sides + i) for i in range(sides)]
    return mesh(name, verts, faces, mat, smooth=True)


def ring_path(offset=7.0, radius=14.0):
    """The bowl's inner edge: a rounded rectangle round the pitch as (point, normal)."""
    hx, hy = PITCH_X + offset, PITCH_Y + offset
    path = []
    corners = [(hx, hy, 0), (-hx, hy, 90), (-hx, -hy, 180), (hx, -hy, 270)]
    for k, (x, y, start) in enumerate(corners):
        cx, cy = x - math.copysign(radius, x), y - math.copysign(radius, y)
        for i in range(13):
            t = math.radians(start + 90 * i / 12)
            n = (math.cos(t), math.sin(t))
            path.append(((cx + radius * n[0], cy + radius * n[1]), n))
        # The straight up to the next corner.
        nx, ny, _ = corners[(k + 1) % 4]
        n = (round(math.cos(math.radians(start + 90))), round(math.sin(math.radians(start + 90))))
        a = path[-1][0]
        bx, by = nx - math.copysign(radius, nx), ny - math.copysign(radius, ny)
        b = (bx + radius * n[0], by + radius * n[1])
        for i in range(1, 12):
            path.append(((a[0] + (b[0] - a[0]) * i / 12, a[1] + (b[1] - a[1]) * i / 12), n))
    return path, True


def side_path(side, length, offset=7.0):
    """The inner edge of a straight stand: side 'n', 's', 'e' or 'w'."""
    n = {"n": (0, 1), "s": (0, -1), "e": (1, 0), "w": (-1, 0)}[side]
    d = (PITCH_Y if n[0] == 0 else PITCH_X) + offset
    t = (-n[1], n[0])
    path = []
    for i in range(13):
        s = (i / 12 - 0.5) * length
        path.append(((n[0] * d + t[0] * s, n[1] * d + t[1] * s), n))
    return path, False


def sweep(name, path, profile, mat, smooth=False):
    """The surface of `profile` (offset, height) pairs carried along `path`; UV in metres."""
    points, closed = path
    verts, uvs, faces = [], [], []
    u = 0.0
    count = len(points) + (1 if closed else 0)
    prev = None
    for i in range(count):
        (x, y), n = points[i % len(points)]
        mid = profile[len(profile) // 2][0]
        here = (x + n[0] * mid, y + n[1] * mid)
        if prev:
            u += math.dist(prev, here)
        prev = here
        v = 0.0
        last = None
        for o, h in profile:
            if last:
                v += math.dist(last, (o, h))
            last = (o, h)
            verts.append((x + n[0] * o, y + n[1] * o, h))
            uvs.append((u, v))
    k = len(profile)
    for i in range(count - 1):
        for j in range(k - 1):
            a = i * k + j
            faces.append((a, a + k, a + k + 1, a + 1))
    return mesh(name, verts, faces, mat, uvs, smooth)


def end_caps(name, path, outline, mat):
    """Closes both ends of a straight stand with its cross-section `outline`."""
    points, closed = path
    if closed:
        return
    for i in (0, -1):
        (x, y), n = points[i]
        verts = [(x + n[0] * o, y + n[1] * o, h) for o, h in outline]
        mesh(name, verts, [tuple(range(len(verts)))], mat)


def pitch(size, look, mats):
    mesh(
        "pitch",
        [(-57, -38.5, 0.06), (57, -38.5, 0.06), (57, 38.5, 0.06), (-57, 38.5, 0.06)],
        [(0, 1, 2, 3)],
        turf(look, size),
    )
    white = plain("line", [(0.55, 0.55, 0.5), (0.8, 0.8, 0.78), (0.95, 0.95, 0.95)][look], 0.9)
    w = 0.42

    def stripe(x0, y0, x1, y1):
        x0, x1, y0, y1 = min(x0, x1), max(x0, x1), min(y0, y1), max(y0, y1)
        box("line", ((x0 + x1) / 2, (y0 + y1) / 2, 0.08), (x1 - x0 + w, y1 - y0 + w, 0.04), white)

    for y in (-34, 34):
        stripe(-52.5, y, 52.5, y)
    for x in (-52.5, 0, 52.5):
        stripe(x, -34, x, 34)
    for s in (-1, 1):
        for depth, half in ((16.5, 20.15), (5.5, 9.16)):
            stripe(s * 52.5, -half, s * (52.5 - depth), -half)
            stripe(s * 52.5, half, s * (52.5 - depth), half)
            stripe(s * (52.5 - depth), -half, s * (52.5 - depth), half)
        arc = [a for a in range(-53, 54, 6)]
        pts = [(s * (41.5 - 9.15 * math.cos(math.radians(a))), 9.15 * math.sin(math.radians(a))) for a in arc]
        for a, b in zip(pts, pts[1:]):
            beam("line", (*a, 0.08), (*b, 0.08), w / 2, white)
        for a, b in (((-3.66, 0), (-3.66, 2.44)), ((3.66, 0), (3.66, 2.44)), ((-3.66, 2.44), (3.66, 2.44))):
            beam("goal", (s * 52.5, *a), (s * 52.5, *b), 0.22, mats["white"])
        net = plain("net", (0.75, 0.78, 0.8), 0.9)
        next(n for n in net.node_tree.nodes if n.type == "BSDF_PRINCIPLED").inputs["Alpha"].default_value = 0.3
        mesh(
            "net",
            [(s * 52.5, -3.66, 2.4), (s * 52.5, 3.66, 2.4), (s * 55, 3.66, 0.1), (s * 55, -3.66, 0.1)],
            [(0, 1, 2, 3)],
            net,
        )
    circle = [(9.15 * math.cos(math.radians(a)), 9.15 * math.sin(math.radians(a))) for a in range(0, 361, 10)]
    for a, b in zip(circle, circle[1:]):
        beam("line", (*a, 0.08), (*b, 0.08), w / 2, white)


# Number of a block of seats: its turn to be a standing terrace, as a sortable key.
blocks = {}


def numbered_seats(path, slope, tier, colour, look):
    """The material of a tier's seats, its blocks numbered on in `blocks`. The terraces begin
    behind the left goal, then come the other end, the corners, the near and the far side."""
    points, closed = path
    first, u, last = len(blocks) + 1, 0.0, None
    sums = {}
    for (x, y), n in points + points[:1] * closed:
        # sweep() measures along the upper point of a two-point profile.
        here = (x + n[0] * slope[1][0], y + n[1] * slope[1][0])
        u += math.dist(last, here) if last else 0
        last = here
        sums.setdefault(int(u / BLOCK), []).append((x, y))
    for k in range(int(u / BLOCK) + 1):
        near = sums.get(k) or sums[min(sums, key=lambda j: abs(j - k))]
        x, y = (sum(p[i] for p in near) / len(near) for i in (0, 1))
        if abs(y) < 28 and abs(x) > 50:
            turn = (0 if x < 0 else 1, tier, abs(y))
        elif abs(x) > 46:
            turn = (2, tier, x)
        else:
            turn = (3 if y < 0 else 4, tier, x)
        blocks[first + k] = turn
    return seats(f"seats-{first}", [(1, 0, 0), (0, 1, 0)][colour], look, first)


def stand(path, tiers, mats, name, back=None, facade="wall"):
    """A stand of `tiers` (offset, height, depth, rise, seats), with its back wall; `seats`
    is the club's colour of the tier's seats, 0 or 1."""
    top_o, top_h = 0, 0
    for k, (o, h, depth, rise, mat) in enumerate(tiers):
        front = 1.2 if k == 0 else 2.6
        sweep(f"{name}-front", path, [(o, h - front if k else 0), (o, h)], mats["front"])
        slope = [(o, h), (o + depth, h + rise)]
        sweep(f"{name}-seats", path, slope, numbered_seats(path, slope, k, mat, mats["look"]))
        top_o, top_h = o + depth, h + rise
        if k + 1 < len(tiers):
            # The boxes behind the tier, under the next one.
            sweep(f"{name}-boxes", path, [(top_o, top_h), (top_o + 0.1, tiers[k + 1][1] - 2.0)], mats["window"])
    rim = 1.3
    sweep(f"{name}-rim", path, [(top_o, top_h), (top_o, top_h + rim), (top_o + 0.8, top_h + rim)], mats["concrete"])
    outer = top_o + 0.8
    if facade == "wall":
        sweep(f"{name}-back", path, [(outer, top_h + rim), (outer, 0)], mats["concrete"])
    else:
        h = top_h + rim
        sweep(f"{name}-skin", path, [(outer, h), (outer + 3.0, h * 0.62), (outer + 1.0, h * 0.30)], mats["skin"], True)
        sweep(f"{name}-base", path, [(outer + 1.0, h * 0.30), (outer + 1.0, 0)], mats["window"])
        points, _ = path
        for (x, y), n in points[::2]:
            a = (x + n[0] * (outer + 0.3), y + n[1] * (outer + 0.3), h)
            b = (x + n[0] * (outer + 3.3), y + n[1] * (outer + 3.3), h * 0.62)
            c = (x + n[0] * (outer + 1.3), y + n[1] * (outer + 1.3), 0)
            beam(f"{name}-rib", a, b, 0.3, mats["white"])
            beam(f"{name}-rib", b, c, 0.3, mats["white"])
    outline = [(tiers[0][0], 0)]
    for o, h, depth, rise, _ in tiers:
        outline += [(o, h), (o + depth, h + rise)]
    outline += [(top_o, top_h + rim), (outer, top_h + rim), (outer, 0)]
    end_caps(f"{name}-side", path, outline, mats["concrete"])
    return outer, top_h + rim


def roof(path, inner, outer, height, mats, name, tilt=2.5, masts=0):
    """A cantilever roof from `outer` to `inner` with a glass front edge."""
    glass = inner + (outer - inner) * 0.28
    h_in, h_gl = height + tilt, height + tilt * 0.72
    sweep(f"{name}-sheet", path, [(glass, h_gl), (outer, height), (outer, height - 0.9), (glass, h_gl - 0.9)], mats["roof"])
    sweep(f"{name}-glass", path, [(inner, h_in), (glass, h_gl)], mats["roofglass"])
    sweep(f"{name}-edge", path, [(inner, h_in + 0.5), (inner - 0.3, h_in + 0.5), (inner - 0.3, h_in - 0.6), (inner, h_in - 0.6)], mats["white"])
    points, closed = path
    for i, ((x, y), n) in enumerate(points):
        if i % (2 if closed else 3):
            continue
        p = lambda o, h: (x + n[0] * o, y + n[1] * o, h)
        beam(f"{name}-truss", p(inner, h_in + 0.7), p(outer, height + 0.7), 0.35, mats["white"])
        if masts:
            beam(f"{name}-mast", p(outer, 0), p(outer + 1, height + masts), 0.45, mats["white"])
            beam(f"{name}-cable", p(outer + 1, height + masts), p(inner + 2, h_in + 0.5), 0.16, mats["white"])
        else:
            beam(f"{name}-post", p(outer - 0.5, 0), p(outer - 0.5, height), 0.35, mats["white"])


def tree(x, y, r, mats, rng):
    me = bpy.data.meshes.get("crown")
    if me is None:
        bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=3, radius=1)
        ob = bpy.context.object
        me = ob.data
        me.name = "crown"
        bump = random.Random(5)
        for v in me.vertices:
            v.co *= 1 + bump.uniform(-0.16, 0.16)
        bpy.data.objects.remove(ob)
    for k in range(3):
        ob = bpy.data.objects.new("tree", me.copy())
        ob.data.materials.append(mats["leaf"][rng.randrange(3)])
        a = rng.uniform(0, 6.3)
        d = r * 0.45 * (k > 0)
        ob.location = (x + d * math.cos(a), y + d * math.sin(a), r * (1.05 + 0.35 * (k == 0)))
        ob.scale = (r * rng.uniform(0.75, 1),) * 2 + (r * rng.uniform(0.8, 1.15),)
        ob.rotation_euler[2] = a
        bpy.context.scene.collection.objects.link(ob)


def kiosk(x, y, rot, mats, wagon=False):
    """A stall with an awning, or a beer wagon with tables before it."""
    c, s = math.cos(rot), math.sin(rot)

    def at(u, v, z):
        return (x + c * u - s * v, y + s * u + c * v, z)

    w, d, h = (9.0, 3.6, 3.6) if wagon else (7.5, 5.0, 3.6)
    foot = 0.8 if wagon else 0
    box("kiosk", at(0, 0, foot + h / 2), (w, d, h), mats["white"], rot)
    box("kiosk-roof", at(0, 0.2, foot + h + 0.25), (w + 0.8, d + 0.8, 0.5), mats["awning"], rot)
    box("kiosk-hatch", at(0, -d / 2 - 0.05, foot + h * 0.55), (w * 0.8, 0.2, h * 0.5), mats["window"], rot)
    lip = [at(-w / 2, -d / 2, foot + h), at(w / 2, -d / 2, foot + h), at(w / 2, -d / 2 - 2.6, foot + h - 1.0), at(-w / 2, -d / 2 - 2.6, foot + h - 1.0)]
    mesh("awning", lip, [(0, 3, 2, 1)], mats["awning"])
    if wagon:
        for u in (-2.2, 2.2):
            beam("wheel", at(u, -d / 2 - 0.1, 0.8), at(u, d / 2 + 0.1, 0.8), 0.8, mats["asphalt"], 10)
        beam("bar", at(w / 2, 0, 0.9), at(w / 2 + 2.6, 0, 0.7), 0.2, mats["asphalt"])
    for u in (-4.5, 0, 4.5) if wagon else (-3, 3):
        beam("table", at(u, -d / 2 - 5.2, 0), at(u, -d / 2 - 5.2, 1.2), 0.9, mats["white"], 10)


def toilets(x, y, rot, count, mats):
    """A row of portable toilets."""
    c, s = math.cos(rot), math.sin(rot)
    for i in range(count):
        u = (i - (count - 1) / 2) * 3.6
        box("toilet", (x + c * u, y + s * u, 1.9), (2.8, 2.8, 3.8), mats["toilet"], rot)
        box("toilet-roof", (x + c * u, y + s * u, 4.0), (3.0, 3.0, 0.4), mats["white"], rot)


def stalls(size, reach, comfort, mats):
    """What the ground offers outside: with little comfort (1) a beer wagon and portable
    toilets, then some stalls, then all of them; more round the larger stadiums."""
    rx, ry = reach
    margin = MARGIN[size]
    if size < 2:
        x, y = [(44, -47), (56, -63)][size]
        kiosk(x, y, 0.15, mats, True)
        if comfort == 1:
            toilets([66, 80][size], [-24, -30][size], math.pi / 2, 2 + size, mats)
        places = [[(20, -55, 0.0)], [(74, 14, math.pi / 2), (30, -64, 0.0)]][size]
        # One stall less with medium comfort.
        for place in [[], places[:-1], places][comfort - 1]:
            kiosk(*place, mats)
        return
    front, side = -(ry + margin * 0.45), rx + margin * 0.45
    places = [(x, front, 0) for x in [(34, 60, 8), (40, 16, 64, -8)][size - 2]]
    places += [(side, y, math.pi / 2) for y in [(-20, 12), (-34, 18, -8)][size - 2]]
    places += [(-side, y, -math.pi / 2) for y in [(-6, 22), (10, -14, 34)][size - 2]]
    kiosk(side - 8, front + 4, 0.75, mats, True)
    if comfort == 1:
        toilets(44, front, 0, 5, mats)
        toilets(-side, 4, math.pi / 2, 4, mats)
    for k, place in enumerate(places):
        if comfort == 3 or comfort == 2 and k % 3 == 0:
            kiosk(*place, mats)


def surroundings(size, reach, mats):
    """Paths, car park and trees; `reach` is (x, y) of the stadium's outer wall."""
    rng = random.Random(11)
    rx, ry = reach
    mesh("ground", [(-400, -400, 0), (400, -400, 0), (400, 400, 0), (-400, 400, 0)], [(0, 1, 2, 3)], ground_material(size))
    margin = MARGIN[size]
    px, py = rx + margin, ry + margin
    path, _ = ring_path(0, 10)
    plaza = [(x + math.copysign(px - PITCH_X, x), y + math.copysign(py - PITCH_Y, y)) for (x, y), _ in path]
    mesh("plaza", [(x, y, 0.02) for x, y in plaza], [tuple(range(len(plaza)))], mats["plaza"])
    road_y = -(py + 11)
    mesh("road", [(-400, road_y - 4, 0.03), (400, road_y - 4, 0.03), (400, road_y + 4, 0.03), (-400, road_y + 4, 0.03)], [(0, 1, 2, 3)], mats["asphalt"])
    for x in range(-200, 200, 9):
        box("mark", (x, road_y, 0.05), (4, 0.4, 0.03), mats["white"])
    # The car park on the left, with more cars the bigger the ground is.
    park_x = -(px + 24)
    box("park", (park_x, 0, 0.02), (36, 2 * py * 0.8, 0.04), mats["asphalt"])
    for col in (-13, -4.5, 4.5, 13):
        for i in range(int(py * 1.5 / 3)):
            y = -py * 0.75 + i * 3
            if rng.random() < [0.25, 0.45, 0.65, 0.8][size]:
                paint = mats["cars"][rng.randrange(len(mats["cars"]))]
                box("car", (park_x + col, y, 0.75), (4.4, 1.9, 0.9), paint)
                box("cab", (park_x + col - 0.2, y, 1.45), (2.3, 1.7, 0.7), mats["glass"])
    spots = 0
    while spots < 420:
        x, y = rng.uniform(-190, 190), rng.uniform(-130, 260)
        if abs(x) < px + 5 and abs(y) < py + 5:
            continue
        if abs(y - road_y) < 8 or (abs(x - park_x) < 23 and abs(y) < py * 0.8 + 5):
            continue
        # Woods at the back, loose trees elsewhere.
        if y < py + 8 and rng.random() < 0.72:
            spots += 1
            continue
        tree(x, y, rng.uniform(2.8, 5.2), mats, rng)
        spots += 1


def lit_facade(m):
    """The facade at night: a faint light from inside."""
    nt = m.node_tree
    b = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    tc = nt.nodes.new("ShaderNodeTexCoord")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(tc.outputs["Object"], sep.inputs[0])
    up = math_node(nt, "DIVIDE", sep.outputs[2], 34, True)
    nt.links.new(math_node(nt, "ADD", 0.035, math_node(nt, "MULTIPLY", up, 0.05)), b.inputs["Emission Strength"])
    b.inputs["Emission Color"].default_value = (0.85, 0.92, 1, 1)


def build(size, roofs, look, night):
    """The whole stadium; returns where the light masts stand (x and y of the far right one,
    the others mirror it) and where the score board is: x, y, upper (hanging) or lower edge, turn, hanging."""
    grey = [(0.40, 0.39, 0.36), (0.45, 0.45, 0.44), (0.62, 0.63, 0.64)][look]
    mats = {
        "concrete": weathered("concrete", grey, DIRT, look),
        "front": weathered("front", [(0.5, 0.49, 0.46), (0.6, 0.6, 0.6), (0.85, 0.86, 0.88)][look], DIRT, look),
        "skin": weathered("skin", [(0.52, 0.53, 0.52), (0.56, 0.60, 0.64), (0.60, 0.66, 0.74)][look], DIRT, look, 0.35, 0.1),
        "roof": weathered("roof", [(0.48, 0.49, 0.49), (0.56, 0.59, 0.62), (0.62, 0.66, 0.72)][look], DIRT, look, 0.45, 0.2),
        "glass": plain("glass", [(0.08, 0.1, 0.1), (0.05, 0.12, 0.16), (0.04, 0.16, 0.25)][look], 0.15),
        "white": weathered("white", [(0.62, 0.61, 0.57), (0.75, 0.75, 0.75), (0.9, 0.91, 0.93)][look], DIRT, look, 0.5),
        "plaza": weathered("plaza", [(0.27, 0.265, 0.25), (0.30, 0.30, 0.30), (0.30, 0.30, 0.31)][look], (0.14, 0.15, 0.08), look),
        "head": plain("head", (0.10, 0.105, 0.115), 0.6),
        "asphalt": plain("asphalt", (0.07, 0.07, 0.08), 0.9),
        "leaf": [plain(f"leaf{i}", c, 0.95) for i, c in enumerate([(0.035, 0.10, 0.015), (0.06, 0.15, 0.02), (0.09, 0.17, 0.03)])],
        "cars": [plain(f"car{i}", c, 0.3) for i, c in enumerate([(0.6, 0.03, 0.03), (0.04, 0.1, 0.45), (0.75, 0.76, 0.78), (0.03, 0.03, 0.035), (0.35, 0.37, 0.4)])],
    }

    mats["awning"] = plain("awning", [(0.16, 0.13, 0.10), (0.26, 0.20, 0.14), (0.34, 0.26, 0.17)][look], 0.8)
    mats["toilet"] = plain("toilet", (0.05, 0.15, 0.24), 0.6)
    if night:
        mats["awning"] = plain("awning", (0.30, 0.21, 0.12), emit=[0.15, 0.3, 0.45][look])
    mats["window"] = mats["glass"]
    if night:
        mats["window"] = plain("window", (1.0, 0.66, 0.28), emit=[0.08, 0.22, 0.35][look])
        if look:
            lit_facade(mats["skin"])

    def glassy(_nt, b):
        b.inputs["Base Color"].default_value = (0.55, 0.75, 0.85, 1)
        b.inputs["Roughness"].default_value = 0.1
        b.inputs["Alpha"].default_value = 0.45

    mats["roofglass"] = material("roofglass", glassy)
    mats["look"] = look
    blocks.clear()
    first, second = 0, 1

    pitch(size, look, mats)
    if size == 0:
        far, near = side_path("n", 84), side_path("s", 60)
        o, h = stand(far, [(0, 1.2, 10, 5.5, first)], mats, "far")
        stand(near, [(0, 1.0, 6.5, 3.6, first)], mats, "near")
        for s in "ew":
            stand(side_path(s, 52), [(0, 0.8, 4, 1.8, second)], mats, s)
        if roofs:
            roof(far, 1.5, o + 0.4, h + 4.5, mats, "roof-far")
        if roofs == 2:
            roof(near, 2.0, 7.7, 9.0, mats, "roof-near", 1.2)
            for s in "ew":
                roof(side_path(s, 52), 0.8, 5.0, 6.5, mats, f"roof-{s}", 1.2)
        # The club house, between the far stand and the mast.
        box("house", (-50.5, 48, 2.6), (14, 10, 5.2), mats["front"])
        box("house-roof", (-50.5, 48, 5.5), (15.5, 11.5, 0.6), mats["roof"])
        box("house-glass", (-50.5, 42.9, 2.4), (11, 0.3, 2.2), mats["window"])
        reach = (66, 55)
        hang = (28, PITCH_Y + 7 + 0.6, h + 6.8, 0)
        masts = (64, 47)
        on_stand = (63, 0, 5)
    elif size == 1:
        far, near = side_path("n", 108), side_path("s", 104)
        o, h = stand(far, [(0, 1.5, 18, 10.5, first)], mats, "far")
        stand(near, [(0, 1.2, 13, 6.5, first)], mats, "near")
        for s in "ew":
            stand(side_path(s, 70), [(0, 1.2, 14, 7.5, second)], mats, s)
        if roofs:
            roof(far, 4, o + 0.4, h + 5, mats, "roof-far", 3.0)
        if roofs == 2:
            roof(near, 6.5, 14.2, 12.5, mats, "roof-near", 1.5)
            for s in "ew":
                roof(side_path(s, 70), 4, 15.2, 14, mats, f"roof-{s}", 2.0)
        reach = (76, 62)
        hang = (40, PITCH_Y + 7 + 3.1, h + 7.3, 0)
        masts = (68, 50)
        on_stand = (72, 0, 11)
    else:
        bowl = ring_path()
        if size == 2:
            tiers = [(0, 1.4, 15, 7.0, first), (14.5, 12.0, 15, 10.5, second)]
        else:
            tiers = [(0, 1.4, 16, 7.5, first), (15.5, 12.0, 11, 6.5, second), (26, 22.5, 16, 12.5, first)]
        o, h = stand(bowl, tiers, mats, "bowl", facade="skin")
        depth = tiers[-1][0] + tiers[-1][2]
        inner = depth * (0.42 if roofs == 1 else 0.46 if size == 2 else 0.5)
        if roofs == 1:
            # The far straight and both far corners; the stands behind the goals stay free for
            # the score board.
            points, _ = bowl
            part = ([p for p in points if p[0][1] > 26], False)
            part[0].sort(key=lambda p: math.atan2(p[0][1], p[0][0]))
            roof(part, inner, o + 1.5, h + 6, mats, "roof", 3.0)
        elif roofs == 2:
            roof(bowl, inner, o + 1.5, h + 6, mats, "roof", 3.0, masts=9 if size == 3 else 0)
        reach = (PITCH_X + 7 + o + 4, PITCH_Y + 7 + o + 4)
        # The far right corner of the roof's front edge.
        out_by = 14 + (inner - 1.2)
        hang = (PITCH_X + 7 - 14 + out_by * 0.707, PITCH_Y + 7 - 14 + out_by * 0.707, h + 8.2, -CORNER)
        # Outside the bowl's round corners.
        out_by = (14 + o + 6) * 0.707
        masts = (PITCH_X - 7 + out_by, PITCH_Y - 7 + out_by)
        on_stand = (PITCH_X + 7 + o - 1, 0, h + 1)
    surroundings(size, reach, mats)
    # On the stand that has no roof yet; below the roof when all stands have one.
    board = (*hang, True) if roofs == 2 else (*on_stand, -SIDE, False)
    rim = (ring_path()[0], inner - 1.2, h + 9.6) if size == 3 and roofs == 2 else None
    return masts, rim, board, mats, h, reach


LAMP = (1.0, 0.98, 0.9)


def lights(level, masts, rim, mats, size):
    """The floodlights: four masts in the corners with LED heads, or rows of lamps on the roof's edge."""
    lamp = plain("lamp", LAMP, 0.4, emit=5.0)
    frame = mats["white"]
    if rim:
        points, offset, z = rim
        far = [p for p in points if p[0][1] > 8]
        far.sort(key=lambda p: math.atan2(p[0][1], p[0][0]))
        for i, ((x, y), n) in enumerate(far):
            if i % [8, 4, 2][level - 1]:
                continue
            at = (x + n[0] * offset, y + n[1] * offset)
            rot = math.atan2(n[1], n[0]) + math.pi / 2
            box("head", (at[0], at[1], z), (7.4, 0.8, 5.0), mats["asphalt"], rot)
            for u in (-1.75, 1.75):
                c, s = math.cos(rot), math.sin(rot)
                box("lamp", (at[0] + c * u - n[0] * 0.6, at[1] + s * u - n[1] * 0.6, z), (2.9, 0.3, 3.8), lamp, rot)
        return
    top = [15, 22, 34, 46][size]
    cols, rows = [(3, 2), (4, 3), (5, 4)][level - 1]
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * masts[0], sy * masts[1]
            beam("mast", (x, y, 0), (x, y, top), 0.75, frame, 8)
            # The head is turned by 45 degrees towards the pitch.
            rot = math.atan2(sx, -sy)
            pitch_x = 2.5
            w, h = cols * pitch_x + 0.8, rows * pitch_x + 0.8
            c, s = math.cos(rot), math.sin(rot)
            z = top + h / 2 - 0.5
            box("head", (x, y, z), (w, 0.8, h), mats["head"], rot)
            for i in range(cols):
                for j in range(rows):
                    u = (i - (cols - 1) / 2) * pitch_x
                    v = (j - (rows - 1) / 2) * pitch_x
                    box("lamp", (x + c * u - s * 0.6, y + s * u + c * 0.6, z + v), (1.75, 0.3, 1.75), lamp, rot)


def night_lights(reach, size, height):
    """The light of the floodlights, of the street and of the car park after dark."""

    def lamp_at(place, energy, colour, radius):
        data = bpy.data.lights.new("night", "POINT")
        data.energy, data.color, data.shadow_soft_size = energy, colour, radius
        ob = bpy.data.objects.new("night", data)
        ob.location = place
        bpy.context.scene.collection.objects.link(ob)

    z = max(30, height + 5)
    for x in (-42, 0, 42):
        for y in (-22, 22):
            lamp_at((x, y, z), 30000 * (z / 30) ** 1.6, (0.95, 0.98, 1.0), 4)
    for x in range(-160, 200, 36):
        lamp_at((x, -(reach[1] + MARGIN[size] + 4), 8), 1800, (1.0, 0.66, 0.32), 0.5)


# Width and height of the score boards per size and level: on the right stand, which the camera
# sees from the side, and below the roof.
STAND_WALLS = [
    [(18, 8.5), (22, 10.5), (28, 16)],
    [(22, 10.5), (27, 13), (35, 20)],
    [(28, 13), (34, 16), (44, 25)],
    [(32, 15), (38, 18), (48, 28)],
]
WALLS = [
    [(11, 5.5), (15, 7), (23, 11.5)],
    [(13, 6.5), (18, 8.5), (30, 15)],
    [(18, 9), (24, 12), (41, 20)],
    [(20, 10), (28, 14), (48, 23)],
]


def video_wall(level, board, mats, size, look):
    """The score board: an old one with bulbs, one with LED digits, a video wall."""
    old = [0.55, 0.85, 1.0][look]
    x, y, edge, turn, hanging = board
    w, h = (WALLS if hanging else STAND_WALLS)[size][level - 1]
    bw, bh = w, h
    z = edge - 0.8 - bh / 2 if hanging else edge + bh / 2
    c, s = math.cos(turn), math.sin(turn)

    def at(u, d, dz=0.0):
        return (x + c * u + s * d, y + s * u - c * d, z + dz)

    def panel(name, u0, v0, u1, v1, mat, d=0.85):
        """A flat panel on the wall; u and v run from -1 to 1."""
        corners = [at(u * bw / 2, d, v * bh / 2) for u, v in ((u0, v0), (u1, v0), (u1, v1), (u0, v1))]
        mesh(name, corners, [(0, 1, 2, 3)], mat, [(0, 0), (1, 0), (1, 1), (0, 1)])

    def write(text, u, v, size_, mat):
        curve = bpy.data.curves.new("score", "FONT")
        curve.body = text
        curve.align_x, curve.align_y = "CENTER", "CENTER"
        curve.size, curve.offset = bh * size_, bh * 0.018
        curve.space_character = 1.12
        curve.materials.append(mat)
        ob = bpy.data.objects.new("score", curve)
        ob.location = at(u * bw / 2, 1.0, v * bh / 2)
        ob.rotation_euler = (math.pi / 2, 0, turn)
        bpy.context.scene.collection.objects.link(ob)

    for u in (-bw * 0.32, bw * 0.32):
        foot, top = at(u, -0.8), at(u, -0.8, bh / 2 + (1.6 if hanging else 0))
        down = 0 if size < 2 else edge - 12
        beam("wall-post", foot if hanging else (*foot[:2], down), top, 0.3 if hanging else 0.6, mats["white"])
    frame = plain("old-frame", (0.16, 0.11, 0.07), 0.9) if level == 1 else mats["asphalt"]
    if level == 3:
        frame = plain("glowing-frame", (0.35, 0.50, 0.62), emit=0.6 * old)
    rim = 1.0 if level == 3 else 1.8
    box("wall-frame", at(0, 0), (bw + rim, 1.4, bh + rim), frame, turn)
    if level == 1:
        panel("face", -1, -1, 1, 1, plain("face", (0.045, 0.05, 0.04), 0.9))
        write("2:1", 0, 0, 1.15, plain("digits", (0.95, 0.80, 0.50), emit=0.9 * old))
    elif level == 2:
        panel("face", -1, -1, 1, 1, plain("face", (0.006, 0.006, 0.008), 0.5))
        write("2:1", 0, 0, 1.15, plain("digits", (1.0, 0.62, 0.05), emit=1.6 * old))
    else:
        # A screen with the score and the picture of a shot at goal: side by side below the
        # roof, on the stand one above the other, for there the camera sees it narrow.
        def glow(name, rgb, strength):
            return plain(name, rgb, emit=strength * old)

        panel("face", -1, -1, 1, 1, glow("face", (0.0, 0.03, 0.16), 0.8))
        u0, v0, u1, v1 = (0.0, -0.74, 0.98, 0.96) if hanging else (-0.97, -0.97, 0.97, 0.08)

        def scene(name, a0, b0, a1, b1, mat, d):
            """A part of the picture; a and b run from 0 to 1."""
            at_u, at_v = (lambda a: u0 + (u1 - u0) * a), (lambda b: v0 + (v1 - v0) * b)
            panel(name, at_u(a0), at_v(b0), at_u(a1), at_v(b1), mat, d)

        scene("video-crowd", 0, 0.5, 1, 1, glow("video-crowd", (0.035, 0.03, 0.07), 0.8), 0.90)
        scene("video-turf", 0, 0, 1, 0.5, glow("video-turf", (0.03, 0.20, 0.03), 0.9), 0.90)
        white = glow("video-white", (1, 1, 1), 1.5)
        scene("video-bar", 0.36, 0.66, 0.94, 0.76, white, 0.95)
        for a in (0.36, 0.86):
            scene("video-post", a, 0.28, a + 0.08, 0.70, white, 0.95)
        shirt = glow("video-shirt", (0.95, 0.10, 0.05), 1.3)
        scene("video-player", 0.08, 0.14, 0.26, 0.66, shirt, 1.0)
        scene("video-ball", 0.58, 0.14, 0.70, 0.28, white, 1.0)
        if hanging:
            panel("ticker", -1, -1, 1, -0.76, glow("ticker", (1.0, 0.78, 0.10), 1.1), 0.95)
            write("2:1", -0.5, 0.1, 0.92, glow("white-glow", (1, 1, 1), 1.6))
        else:
            write("2:1", 0, 0.58, 0.60, glow("white-glow", (1, 1, 1), 1.6))


# ----- rendering --------------------------------------------------------------------------


def setup(night):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA", "HIP", "METAL", "ONEAPI"):
        try:
            prefs.compute_device_type = kind
        except TypeError:
            continue
        prefs.get_devices()
        if any(d.type == kind for d in prefs.devices):
            for d in prefs.devices:
                d.use = d.type == kind
            scene.cycles.device = "GPU"
            break
    scene.cycles.samples = 96
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 5
    scene.render.resolution_x, scene.render.resolution_y = WIDTH, HEIGHT
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.exposure = -0.22
    world = bpy.data.worlds.new("sky")
    scene.world = world
    world.use_nodes = True
    background = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    background.inputs[0].default_value = (0.16, 0.26, 0.62, 1) if night else (0.50, 0.66, 0.92, 1)
    background.inputs[1].default_value = 0.09 if night else 0.6
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy = 0.10 if night else 4.2
    sun.angle = 0.02
    sun.color = (0.55, 0.7, 1.0) if night else (1.0, 0.91, 0.78)
    ob = bpy.data.objects.new("sun", sun)
    ob.rotation_euler = (math.radians(46), 0, math.radians(-52))
    scene.collection.objects.link(ob)
    return scene


def camera(scene, size):
    cam = bpy.data.cameras.new("camera")
    ob = bpy.data.objects.new("camera", cam)
    scene.collection.objects.link(ob)
    distance = 620
    cam.clip_end = 3000
    cam.angle = 2 * math.atan(VIEW[size] / 2 / distance)
    cam.shift_y = -RAISED[size] / 276
    target = Vector((0, [15, 17, 15, 18][size], [4, 6, 10, 16][size]))
    direction = Vector(
        (-math.sin(AZIMUTH) * math.cos(ELEVATION), -math.cos(AZIMUTH) * math.cos(ELEVATION), math.sin(ELEVATION))
    )
    ob.location = target + distance * direction
    ob.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
    scene.camera = ob


def wanted(name):
    return not filters or any(name.startswith(f) for f in filters)


def render(scene, name):
    scene.render.filepath = f"{out}/{name}.png"
    bpy.ops.render.render(write_still=True)
    print("RENDERED", name, flush=True)


def stadium(time, size, roofs, look):
    key = f"{size}-{roofs}-{look}"
    night = time == "night"
    overlays = [f"{time}-{k}-{key}-{n}" for k in ("light", "board", "stall") if night or k != "light" for n in (1, 2, 3)]
    base, seat = f"{time}-base-{key}", f"{time}-seat-{key}"
    if not any(wanted(n) for n in [base, seat, *overlays]):
        return
    scene = setup(night)
    masts, rim, board, mats, height, reach = build(size, roofs, look, night)
    camera(scene, size)
    if night:
        night_lights(reach, size, height)
    if wanted(base):
        render(scene, base)
    # The overlays: everything built so far only hides what stands behind it.
    before = set(scene.objects)
    for ob in before:
        ob.is_holdout = True
    scene.render.film_transparent = True
    scene.cycles.samples = 32
    for name in overlays:
        if not wanted(name):
            continue
        if "-light-" in name:
            lights(int(name[-1]), masts, rim, mats, size)
        elif "-stall-" in name:
            stalls(size, reach, int(name[-1]), mats)
        else:
            video_wall(int(name[-1]), board, mats, size, look)
        render(scene, name)
        for ob in set(scene.objects) - before:
            bpy.data.objects.remove(ob)
    if wanted(seat):
        for ob in before:
            ob.is_holdout = False
        scene.render.film_transparent = False
        show_seat_mask(scene)
        render(scene, seat)
        with open(f"{out}/blocks-{size}.json", "w") as f:
            json.dump(blocks, f)


for time in ("day", "night"):
    for size in range(4):
        for roofs in range(3):
            for look in range(3):
                stadium(time, size, roofs, look)
