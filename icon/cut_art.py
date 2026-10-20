#!/usr/bin/env python3
"""Cuts the two mascots of the owner's reference picture out of their grounds.

    python3 icon/cut_art.py REFERENCE.png          writes icon/art/mascot_light.png and mascot_dark.png

The reference is one square picture of two halves: the left is the black mascot on white, the right the white
mascot on black. It is not in the repository, so this runs only when the picture is at hand; `make_icon.py` draws
the icons from the two masters that this leaves in `icon/art/`.

Each half is cut the same way, at the full size of the picture:
  1. the ground is what a flood fill from the corners reaches within a few levels of its colour (not a luminance
     key: the black mascot has white highlights and eyes, the white one has black eyes, and all of them stay);
     anything faint under or around the mascot is within those levels and so is ground;
  2. the mascot is the one piece that is left, with its holes (eyes) and its rim;
  3. the mask is blurred a little and cut softly in the middle, so the edge is smooth and anti-aliased;
  4. the colours of the outer pixels are taken from a few pixels further in, so that no trace of the ground's colour
     is left at the edge (it would show as a light halo on black or a dark one on white);
  5. the result is trimmed, with the same transparent margin on all four sides.
"""
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
# The halves meet in a soft seam around x = 1429..1450 of the 2880-wide picture: stay clear of it.
HALVES = {"mascot_light": (0, 1420), "mascot_dark": (1460, 2880)}
TOLERANCE = 12   # how far from the ground's colour a pixel may be and still be ground (its grain is +-4)
ERODE = 3        # the outer band whose colours come from further in, in pixels of the picture
BLUR = 2.5       # the mask is blurred this much, then cut with a short ramp
MARGIN = 40      # the transparent margin of a master, in pixels of the picture


def two_level(flags):
    # `.copy()`: an image that `fromarray` made shares the array's buffer, and `floodfill` then does not write back.
    return Image.fromarray((flags * 255).astype(np.uint8)).copy()


def flood(candidate, seeds):
    """The pixels of `candidate` that connect to a seed."""
    pic = two_level(candidate)
    for seed in seeds:
        if pic.getpixel(seed) == 255:
            ImageDraw.floodfill(pic, seed, 128)
    return np.asarray(pic) == 128


def bleed(rgb, known, steps):
    """Gives what is not `known` the colour of the known pixels next to it, one ring of pixels a step."""
    rgb = rgb.astype(np.float32)
    known = known.copy()
    for _ in range(steps):
        weight = known.astype(np.float32)
        total = np.zeros_like(rgb)
        count = np.zeros(known.shape, np.float32)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                if dy or dx:
                    count += np.roll(weight, (dy, dx), (0, 1))
                    total += np.roll(rgb * weight[..., None], (dy, dx), (0, 1))
        fill = ~known & (count > 0)
        rgb[fill] = total[fill] / count[fill][:, None]
        known |= fill
    return rgb


def silhouette(half):
    """The mascot's pixels as one piece, from the ground that surrounds it."""
    height, width, _ = half.shape
    edge = np.concatenate([half[:30].reshape(-1, 3), half[-30:].reshape(-1, 3),
                           half[:, :30].reshape(-1, 3), half[:, -30:].reshape(-1, 3)])
    ground = np.median(edge, axis=0).astype(np.int16)
    distance = np.abs(half.astype(np.int16) - ground).max(axis=2)
    reached = flood(distance <= TOLERANCE, [(5, 5), (width - 6, 5), (5, height - 6), (width - 6, height - 6)])
    mascot = ~reached
    # Specks of grain that the fill did not reach are not part of it.
    ys, xs = np.nonzero(mascot)
    seed = (int(np.median(xs)), int(np.median(ys)))
    pic = two_level(mascot)
    if pic.getpixel(seed) != 255:
        raise SystemExit("the middle of the mascot is not in its mask: the halves are not where this expects them")
    ImageDraw.floodfill(pic, seed, 128)
    return np.asarray(pic) == 128


def cut(half):
    piece = silhouette(half)
    blurred = two_level(piece).filter(ImageFilter.GaussianBlur(BLUR))
    alpha = np.clip((np.asarray(blurred, np.float32) / 255.0 - 0.25) / 0.5, 0.0, 1.0)
    core = np.asarray(two_level(piece).filter(ImageFilter.MinFilter(2 * ERODE + 1))) > 0
    rgb = bleed(half, core, ERODE + 5)
    ys, xs = np.nonzero(alpha > 0.002)
    x0, x1, y0, y1 = xs.min(), xs.max() + 1, ys.min(), ys.max() + 1
    out = np.zeros((y1 - y0 + 2 * MARGIN, x1 - x0 + 2 * MARGIN, 4), np.uint8)
    inner = (slice(MARGIN, MARGIN + y1 - y0), slice(MARGIN, MARGIN + x1 - x0))
    out[inner + (slice(0, 3),)] = np.clip(rgb[y0:y1, x0:x1] + 0.5, 0, 255).astype(np.uint8)
    out[inner + (3,)] = np.clip(alpha[y0:y1, x0:x1] * 255 + 0.5, 0, 255).astype(np.uint8)
    return Image.fromarray(out)


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    picture = np.asarray(Image.open(sys.argv[1]).convert("RGB"))
    if picture.shape[:2] != (2880, 2880):
        raise SystemExit(f"the reference is {picture.shape[1]} x {picture.shape[0]}; this expects 2880 x 2880")
    os.makedirs(os.path.join(HERE, "art"), exist_ok=True)
    for name, (left, right) in HALVES.items():
        master = cut(picture[:, left:right])
        target = os.path.join(HERE, "art", name + ".png")
        master.save(target, optimize=True)
        print("wrote", target, master.size)


if __name__ == "__main__":
    sys.exit(main())
