#!/usr/bin/env python3
"""product_hunt_images.py [--scheme dark|light] [--out DIR]

Makes the five gallery images of the Product Hunt kit (launch/PRODUCT_HUNT.md), 1270 by 760 pixels each, from the stills in docs/img/.

A still of a window is scaled down (never up) to fit inside the canvas with a margin, given rounded corners and a soft shadow, and laid on a
flat ground, so that the window is shown whole and not cut. The first image is the social preview, which has a ground of its own: it is laid
whole on that colour, so that it has no seam. No text is drawn on any image. The same input gives the same picture. It needs Pillow.

  python3 launch/product_hunt_images.py                  # the dark set, into launch/product-hunt/
  python3 launch/product_hunt_images.py --scheme light --out /tmp/ph-light
"""
import argparse
import os
import sys

from PIL import Image, ImageDraw, ImageFilter

WIDTH, HEIGHT = 1270, 760
MARGIN = 36
RADIUS = 12

# The file written, the still it is made from in docs/img/ ({scheme} is dark or light), and whether the still has a ground of its own.
IMAGES = [
    ("01-hero", "social-preview.png", True),
    ("02-thread-at-work", "thread-at-work-{scheme}.png", False),
    ("03-thread-asks", "thread-asks-{scheme}.png", False),
    ("04-branch-ready", "branch-ready-{scheme}.png", False),
    ("05-settings-agents", "settings-agents-{scheme}.png", False),
]

# The flat ground that a window is laid on, and how strong its shadow is, for each scheme.
GROUND = {"dark": ((12, 12, 12), 0.55), "light": ((205, 208, 216), 0.30)}


def lay_whole(still):
    """The still, scaled to fit, on the colour of its own edge."""
    still = still.convert("RGB")
    scale = min(WIDTH / still.width, HEIGHT / still.height)
    size = (round(still.width * scale), round(still.height * scale))
    canvas = Image.new("RGB", (WIDTH, HEIGHT), still.getpixel((0, 0)))
    canvas.paste(still.resize(size, Image.LANCZOS), ((WIDTH - size[0]) // 2, (HEIGHT - size[1]) // 2))
    return canvas, scale


def lay_window(still, scheme):
    """A window's still, scaled down to fit with a margin, rounded, with a shadow, on the scheme's ground."""
    ground, strength = GROUND[scheme]
    still = still.convert("RGB")
    scale = min((WIDTH - 2 * MARGIN) / still.width, (HEIGHT - 2 * MARGIN) / still.height, 1.0)
    size = (round(still.width * scale), round(still.height * scale))
    window = still.resize(size, Image.LANCZOS)
    left, top = (WIDTH - size[0]) // 2, (HEIGHT - size[1]) // 2

    canvas = Image.new("RGB", (WIDTH, HEIGHT), ground)
    shadow = Image.new("L", (WIDTH, HEIGHT), 0)
    ImageDraw.Draw(shadow).rounded_rectangle((left, top + 10, left + size[0], top + size[1] + 10), RADIUS, fill=round(255 * strength))
    shadow = shadow.filter(ImageFilter.GaussianBlur(18))
    canvas.paste(Image.new("RGB", (WIDTH, HEIGHT), (0, 0, 0)), (0, 0), shadow)

    mask = Image.new("L", size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size[0] - 1, size[1] - 1), RADIUS, fill=255)
    canvas.paste(window, (left, top), mask)
    return canvas, scale


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    root = os.path.dirname(here)
    ask = argparse.ArgumentParser(description="Make the five Product Hunt gallery images from the stills in docs/img/.")
    ask.add_argument("--scheme", choices=sorted(GROUND), default="dark")
    ask.add_argument("--out", default=os.path.join(here, "product-hunt"))
    given = ask.parse_args()
    os.makedirs(given.out, exist_ok=True)
    for name, still, whole in IMAGES:
        source = os.path.join(root, "docs", "img", still.format(scheme=given.scheme))
        if not os.path.isfile(source):
            sys.exit(f"product_hunt_images: {source} is not there")
        image = Image.open(source)
        picture, scale = lay_whole(image) if whole else lay_window(image, given.scheme)
        target = os.path.join(given.out, f"{name}.png")
        picture.save(target, optimize=True)
        print(f"{target}: {picture.width}x{picture.height}, {os.path.getsize(target)} bytes, the still at {scale:.3f}")


if __name__ == "__main__":
    main()
