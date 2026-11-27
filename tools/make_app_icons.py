#!/usr/bin/env python3
"""Draws the three colourways of the app's icon: Ember, Moss and Slate.

    python3 tools/make_app_icons.py              writes assets/app-icons/ember.png, moss.png and slate.png
    python3 tools/make_app_icons.py --out DIR    writes them into DIR
    python3 tools/make_app_icons.py --check      draws them again and says whether the files of assets/app-icons are what this draws
                                                 (the same seed gives the same bytes), and exits 1 when one is not

Each is the creature of the dark icon (the white master of icon/art/mascot_dark.png) on the plate of a macOS icon (a squircle, 100 of the
1024 grid in from every edge) whose colour goes from the top colour to the foot colour of its row of COLOURWAYS, drawn as icon/make_icon.py
draws its own two: the plate's soft light at the top, the 1 px inner rim, the plate's shadow, the creature's shadow, and the creature
standing where it stands in the dark icon and as big (the same area), so that the Dock does not jump when the colourway is changed.
They are 512 pixels, which is the Dock's largest size at two pixels to the point.

Needs numpy and nothing else: the pictures are read and written here with zlib, and nothing is fetched. The one thing that is random is
the dither that keeps the plate's gradient from showing its steps in eight bits; it is made from SEED by a fixed formula (not numpy's
generators, whose streams may change), so the same numbers give the same files on every machine.
"""
import math
import os
import struct
import sys
import zlib

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
ART = os.path.join(ROOT, "icon", "art")
OUT = os.path.join(ROOT, "assets", "app-icons")

SEED = 1126
# The size of one picture in pixels, and the grid that icon/make_icon.py draws on (the plate is 824 of its 1024, 100 from every edge).
SIZE = 512
GRID = 1024
INSET = 100
# The height of the light icon's creature on the grid; the dark icon's is made to the same area.
MASCOT_HEIGHT = 520
# The faint light at the top of the plate (its strength, and how far down it reaches as a part of the height), and the strength of the rim.
GLOW = (0.08, 0.5)
RIM = 0.30
# The creature's own soft shadow on the plate: how dark, and how far down and how soft in points of the grid.
UNDER = (0.20, 14.0, 12.0)

# The colourways: the plate's top colour and its foot colour, RGB. The same numbers are `AppIconArt::plate` (src/config/app_icon_art.rs): a test reads both
# and fails when they differ, so a colour is changed in both places.
COLOURWAYS = {
    "ember": ((255, 146, 84), (226, 74, 46)),
    "moss": ((112, 168, 112), (46, 104, 72)),
    "slate": ((128, 144, 168), (52, 66, 90)),
}


# ---- pictures: PNG in and out, as RGBA arrays ---------------------------------------------------------------------------------------


def read_png(path):
    """An 8-bit RGBA PNG without interlacing as an array of height x width x 4 bytes. The five filters are undone here."""
    with open(path, "rb") as source:
        data = source.read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise SystemExit(f"{path} is not a PNG")
    at, header, idat = 8, None, []
    while at < len(data):
        length, kind = struct.unpack(">I4s", data[at:at + 8])
        body = data[at + 8:at + 8 + length]
        at += 12 + length
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat.append(body)
        elif kind == b"IEND":
            break
    width, height, depth, colour, _, _, interlace = header
    if (depth, colour, interlace) != (8, 6, 0):
        raise SystemExit(f"{path} is not an 8-bit RGBA PNG without interlacing: {header}")
    stride = width * 4
    raw = np.frombuffer(zlib.decompress(b"".join(idat)), np.uint8).reshape(height, stride + 1)
    out = np.zeros((height, stride), np.uint8)
    for y in range(height):
        kind, line = int(raw[y, 0]), raw[y, 1:]
        prior = out[y - 1] if y else np.zeros(stride, np.uint8)
        if kind == 0:
            row = line
        elif kind == 1:
            row = (np.cumsum(line.reshape(width, 4).astype(np.uint64), axis=0) % 256).astype(np.uint8).reshape(stride)
        elif kind == 2:
            row = (line.astype(np.uint16) + prior) % 256
        elif kind == 3:
            above, new, mine = prior.tolist(), [0] * stride, line.tolist()
            for i in range(stride):
                new[i] = (mine[i] + (((new[i - 4] if i >= 4 else 0) + above[i]) >> 1)) & 255
            row = np.array(new)
        elif kind == 4:
            above, new, mine = prior.tolist(), [0] * stride, line.tolist()
            for i in range(stride):
                a = new[i - 4] if i >= 4 else 0
                b = above[i]
                c = above[i - 4] if i >= 4 else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                near = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                new[i] = (mine[i] + near) & 255
            row = np.array(new)
        else:
            raise SystemExit(f"{path}: a row with the filter {kind}")
        out[y] = row
    return out.reshape(height, width, 4)


def png_bytes(rgba):
    """The bytes of an 8-bit RGBA PNG of the array, every row filtered by `Up` (a plate that goes from one colour to another is mostly the row above)."""
    height, width, _ = rgba.shape
    rows = [b"\x02" + ((rgba[y].astype(np.int16) - (rgba[y - 1] if y else 0)) & 255).astype(np.uint8).tobytes() for y in range(height)]

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b""))


# ---- drawing ----------------------------------------------------------------------------------------------------------------------


def area_weights(old, new):
    """The matrix, new x old, that averages the old pixels under each new one; a pixel that is partly under it counts by its share."""
    edges = np.arange(new + 1) * (old / new)
    weights = np.zeros((new, old), np.float32)
    for i in range(new):
        a, b = edges[i], edges[i + 1]
        for j in range(int(a), min(int(math.ceil(b)), old)):
            weights[i, j] = min(b, j + 1) - max(a, j)
        weights[i] /= weights[i].sum()
    return weights


def resized(rgba, width, height):
    """The picture scaled down to width x height by the area that each new pixel covers, on the colours weighted by their alpha (a clear edge does not darken)."""
    planes = rgba.astype(np.float32) / 255.0
    planes[..., :3] *= planes[..., 3:4]
    wy, wx = area_weights(rgba.shape[0], height), area_weights(rgba.shape[1], width)
    out = np.stack([wy @ planes[..., c] @ wx.T for c in range(4)], axis=2)
    return out  # premultiplied, 0..1


def master_facts(rgba):
    """What is read from a master once: the box of what is more than half there (left, top, right, bottom), the mass of its alpha, and where that mass is."""
    alpha = rgba[..., 3].astype(np.float32) / 255.0
    ys, xs = np.nonzero(alpha > 0.5)
    box = (int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1)
    return box, float(alpha.sum()), (float(xs.mean()), float(ys.mean()))


def squircle(inset, exponent=5.0, oversample=4):
    """The coverage of the shape of a macOS icon, a superellipse and not a rounded rectangle, `inset` pixels in from every edge, with soft edges."""
    n = SIZE * oversample
    axis = (np.arange(n, dtype=np.float64) + 0.5) / oversample - SIZE / 2
    half = SIZE / 2 - inset
    inside = (np.abs(axis[None, :]) / half) ** exponent + (np.abs(axis[:, None]) / half) ** exponent <= 1.0
    return inside.reshape(SIZE, oversample, SIZE, oversample).mean(axis=(1, 3)).astype(np.float32)


def blurred(plane, sigma):
    """A Gaussian blur of a plane by its spectrum: the plane has room round what it holds, so what wraps round is nothing."""
    fy, fx = np.fft.fftfreq(plane.shape[0])[:, None], np.fft.fftfreq(plane.shape[1])[None, :]
    gain = np.exp(-2.0 * (math.pi * sigma) ** 2 * (fx ** 2 + fy ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(plane) * gain)).astype(np.float32)


def noise(shape):
    """A plane of numbers in [0, 1) that are the same on every machine: the finish of splitmix64 on the place of each, from SEED."""
    n = int(np.prod(shape))
    with np.errstate(over="ignore"):
        x = np.arange(n, dtype=np.uint64) + np.uint64(SEED) * np.uint64(0x9E3779B97F4A7C15)
        x = (x ^ (x >> np.uint64(30))) * np.uint64(0xBF58476D1CE4E5B9)
        x = (x ^ (x >> np.uint64(27))) * np.uint64(0x94D049BB133111EB)
        x = x ^ (x >> np.uint64(31))
    return ((x >> np.uint64(11)).astype(np.float64) / float(1 << 53)).reshape(shape).astype(np.float32)


def over(below, above):
    """`above` over `below`, both premultiplied RGBA planes in 0..1 (height x width x 4)."""
    return above + below * (1.0 - above[..., 3:4])


def flat(rgb_255, alpha):
    """A premultiplied plane of one colour (0..255) with the alpha plane given."""
    plane = np.zeros(alpha.shape + (4,), np.float32)
    plane[..., :3] = (np.asarray(rgb_255, np.float32) / 255.0) * alpha[..., None]
    plane[..., 3] = alpha
    return plane


class Master:
    """The white creature, read and measured once, and the light icon's creature measured to scale it by."""

    def __init__(self):
        self.pixels = read_png(os.path.join(ART, "mascot_dark.png"))
        self.box, self.area, self.mass = master_facts(self.pixels)
        light = master_facts(read_png(os.path.join(ART, "mascot_light.png")))
        # The height of the light icon's creature on the grid is MASCOT_HEIGHT; the dark one is scaled until it covers the same area.
        self.scale = MASCOT_HEIGHT / (light[0][3] - light[0][1]) * math.sqrt(light[1] / self.area) * SIZE / GRID

    def placed(self):
        """The creature at its size, premultiplied, and the corner of the picture that it goes at: its optical middle (half-way between the middle of its box and its centre of mass) is
        the middle of the plate."""
        left, top, right, bottom = self.box
        trimmed = self.pixels[top:bottom, left:right]
        width, height = max(1, round(trimmed.shape[1] * self.scale)), max(1, round(trimmed.shape[0] * self.scale))
        small = resized(trimmed, width, height)
        middle_x = ((right - left) / 2 + (self.mass[0] - left)) / 2
        middle_y = ((bottom - top) / 2 + (self.mass[1] - top)) / 2
        return small, (round(SIZE / 2 - middle_x * self.scale), round(SIZE / 2 - middle_y * self.scale))


def drawn(top, foot, master):
    """One picture: the plate's shadow, the plate with its light and rim, the creature's shadow and the creature, as RGBA bytes."""
    k = SIZE / GRID
    plate = squircle(INSET * k)
    canvas = np.zeros((SIZE, SIZE, 4), np.float32)

    # The plate's shadow: a sigma of 14 on the grid, 12 down, 30 % black.
    shift = round(12 * k)
    moved = np.zeros_like(plate)
    moved[shift:] = plate[:SIZE - shift]
    canvas = over(canvas, flat((0, 0, 0), blurred(moved, 14 * k) * 0.30))

    # The plate: a gradient from the top colour to the foot's, with a light that fades out down its upper part.
    y = np.linspace(0.0, 1.0, SIZE, dtype=np.float32)[:, None, None]
    body = np.asarray(top, np.float32) * (1 - y) + np.asarray(foot, np.float32) * y
    strength, reach = GLOW
    fade = np.clip(1.0 - y / reach, 0.0, 1.0) ** 1.6 * strength
    body = np.broadcast_to(body * (1 - fade) + 255.0 * fade, (SIZE, SIZE, 3))
    layer = np.zeros((SIZE, SIZE, 4), np.float32)
    layer[..., :3] = body / 255.0 * plate[..., None]
    layer[..., 3] = plate
    canvas = over(canvas, layer)

    # The 1 px inner rim, brighter at the top than at the foot.
    ring = np.clip(plate - squircle((INSET + 1.2) * k), 0.0, 1.0)
    row = np.linspace(0.0, 1.0, SIZE, dtype=np.float32)[:, None]
    canvas = over(canvas, flat((255, 255, 255), ring * RIM * np.clip(1.0 - row * 1.1, 0.12, 1.0)))

    # The creature, and its own soft shadow under it.
    small, (left, top_edge) = master.placed()
    stand = np.zeros((SIZE, SIZE, 4), np.float32)
    h, w = small.shape[:2]
    # What falls outside the picture is cut (the creature is well inside the plate; this only keeps a bad number from raising).
    y0, x0 = max(top_edge, 0), max(left, 0)
    y1, x1 = min(top_edge + h, SIZE), min(left + w, SIZE)
    stand[y0:y1, x0:x1] = small[y0 - top_edge:y1 - top_edge, x0 - left:x1 - left]
    darkness, drop, soft = UNDER
    under = np.zeros((SIZE, SIZE), np.float32)
    drop_px = round(drop * k)
    under[drop_px:] = stand[:SIZE - drop_px, :, 3]
    canvas = over(canvas, flat((0, 0, 0), blurred(under, soft * k) * darkness))
    canvas = over(canvas, stand)

    # To bytes: the colours un-premultiplied and dithered by a seeded plane, the alpha rounded.
    alpha = canvas[..., 3]
    colour = np.where(alpha[..., None] > 1e-6, canvas[..., :3] / np.maximum(alpha[..., None], 1e-6), 0.0) * 255.0
    colour = colour + (noise((SIZE, SIZE, 1)) - 0.5)
    out = np.zeros((SIZE, SIZE, 4), np.uint8)
    out[..., :3] = np.clip(np.floor(colour + 0.5), 0, 255).astype(np.uint8)
    out[..., 3] = np.clip(np.floor(alpha * 255.0 + 0.5), 0, 255).astype(np.uint8)
    return out


def make(out_dir):
    """Every colourway's PNG as bytes, by name."""
    master = Master()
    return {name: png_bytes(drawn(top, foot, master)) for name, (top, foot) in COLOURWAYS.items()}


def main(argv):
    out_dir = OUT
    if "--out" in argv:
        out_dir = argv[argv.index("--out") + 1]
    made = make(out_dir)
    if "--check" in argv:
        stale = []
        for name, data in made.items():
            path = os.path.join(OUT, name + ".png")
            if not os.path.isfile(path) or open(path, "rb").read() != data:
                stale.append(name)
        print("the files are what this draws" if not stale else "not what this draws: " + ", ".join(stale))
        return 1 if stale else 0
    os.makedirs(out_dir, exist_ok=True)
    for name, data in made.items():
        with open(os.path.join(out_dir, name + ".png"), "wb") as out:
            out.write(data)
        print("wrote", os.path.join(out_dir, name + ".png"), len(data), "bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
