#!/usr/bin/env python3
"""Draws the app icon and packs it as AppIcon.icns.

    python3 icon/make_icon.py            the icon, as AppIcon.icns
    python3 icon/make_icon.py --layers   the same as layers, for Icon Composer

Needs Pillow and macOS's iconutil. Everything is drawn at four times the size
and scaled down, so the edges are smooth at every size of the set.
"""
import math
import os
import shutil
import subprocess
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
SIZE = 1024
SCALE = 4
BIG = SIZE * SCALE


def lerp(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(len(a)))


def gradient(size, top, bottom, angle=90.0):
    """A linear gradient; angle 90 runs from the top to the bottom."""
    width, height = size
    base = Image.new("RGBA", (1, 256))
    pixels = base.load()
    for y in range(256):
        pixels[0, y] = tuple(int(v) for v in lerp(top, bottom, y / 255))
    strip = base.resize((256, 256), Image.BILINEAR)
    strip = strip.rotate(90 - angle, resample=Image.BICUBIC, expand=False)
    return strip.resize((width, height), Image.BICUBIC)


def squircle(size, inset, exponent=5.0):
    """The shape of a macOS icon: a superellipse, not a rounded rectangle."""
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)
    half = (size - 2 * inset) / 2
    centre = size / 2
    points = []
    steps = 720
    for i in range(steps):
        t = 2 * math.pi * i / steps
        c, s = math.cos(t), math.sin(t)
        x = centre + half * math.copysign(abs(c) ** (2 / exponent), c)
        y = centre + half * math.copysign(abs(s) ** (2 / exponent), s)
        points.append((x, y))
    draw.polygon(points, fill=255)
    return mask


def capsule(draw, a, b, width, fill):
    draw.line([a, b], fill=fill, width=int(width))
    radius = width / 2
    for x, y in (a, b):
        draw.ellipse([x - radius, y - radius, x + radius, y + radius], fill=fill)


def glyph():
    """The letter C, and the cursor of a prompt in its mouth, each as a mask the size of the icon."""
    centre = (500 * SCALE, 512 * SCALE)
    radius, thickness, half_gap = 215, 112, 45
    letter = Image.new("L", (BIG, BIG), 0)
    ld = ImageDraw.Draw(letter)
    outer = radius + thickness / 2
    box = [
        centre[0] - outer * SCALE, centre[1] - outer * SCALE,
        centre[0] + outer * SCALE, centre[1] + outer * SCALE,
    ]
    # PIL measures angles clockwise from the right: the gap is around 0 degrees.
    ld.arc(box, start=half_gap, end=360 - half_gap, fill=255, width=int(thickness * SCALE))
    for sign in (-1, 1):
        angle = math.radians(sign * half_gap)
        x = centre[0] + math.cos(angle) * radius * SCALE
        y = centre[1] + math.sin(angle) * radius * SCALE
        r = thickness * SCALE / 2
        ld.ellipse([x - r, y - r, x + r, y + r], fill=255)
    # A block, taller than wide, as a terminal draws its cursor.
    block = Image.new("L", (BIG, BIG), 0)
    ImageDraw.Draw(block).rounded_rectangle(
        [v * SCALE for v in (582, 436, 658, 588)], radius=14 * SCALE, fill=255
    )
    return letter, block


def centred_glyph():
    """The C and the cursor, both together in the middle."""
    letter, block = glyph()
    left, top, right, bottom = ImageChops.lighter(letter, block).getbbox()
    dx = BIG // 2 - (left + right) // 2
    dy = BIG // 2 - (top + bottom) // 2
    return ImageChops.offset(letter, dx, dy), ImageChops.offset(block, dx, dy)


def draw_icon():
    inset = 100 * SCALE
    body_mask = squircle(BIG, inset)

    # The shadow under the body.
    shadow = Image.new("L", (BIG, BIG), 0)
    shadow.paste(body_mask, (0, 14 * SCALE))
    shadow = shadow.filter(ImageFilter.GaussianBlur(22 * SCALE))
    shadow = shadow.point(lambda v: int(v * 0.45))
    canvas = Image.new("RGBA", (BIG, BIG), (0, 0, 0, 0))
    canvas.paste(Image.new("RGBA", (BIG, BIG), (0, 0, 0, 255)), (0, 0), shadow)

    # The body: deep blue-black glass, lighter at the top.
    body = gradient((BIG, BIG), (46, 52, 84, 255), (12, 14, 24, 255), 90)
    # A glow behind the glyph.
    glow = Image.new("RGBA", (BIG, BIG), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    cx, cy, r = 600 * SCALE, 470 * SCALE, 330 * SCALE
    gd.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(90, 120, 255, 120))
    glow = glow.filter(ImageFilter.GaussianBlur(150 * SCALE))
    body = Image.alpha_composite(body, glow)
    # The sheen: light that fades out over the upper half of the body.
    fade = Image.linear_gradient("L").resize((BIG, BIG)).transpose(Image.FLIP_TOP_BOTTOM)
    fade = fade.point(lambda v: int(max(0, v - 128) * 2 * 0.17))
    body = Image.alpha_composite(body, Image.merge("RGBA", (
        Image.new("L", (BIG, BIG), 255),
        Image.new("L", (BIG, BIG), 255),
        Image.new("L", (BIG, BIG), 255),
        fade,
    )))
    canvas.paste(body, (0, 0), body_mask)

    # A hairline of light around the edge.
    inner = squircle(BIG, inset + 2 * SCALE)
    rim = ImageChops.subtract(body_mask, inner)
    rim_colour = gradient((BIG, BIG), (255, 255, 255, 70), (255, 255, 255, 6), 90)
    canvas.paste(rim_colour, (0, 0), rim)

    # The C of the name, and the cursor after it.
    letter, block = centred_glyph()

    fill = gradient((BIG, BIG), (255, 255, 255, 255), (150, 190, 255, 255), 55)
    halo = letter.filter(ImageFilter.GaussianBlur(34 * SCALE)).point(lambda v: int(v * 0.55))
    canvas.paste(Image.new("RGBA", (BIG, BIG), (110, 150, 255, 255)), (0, 0), halo)
    canvas.paste(fill, (0, 0), letter)
    cursor_halo = block.filter(ImageFilter.GaussianBlur(16 * SCALE)).point(lambda v: int(v * 0.8))
    canvas.paste(Image.new("RGBA", (BIG, BIG), (140, 175, 255, 255)), (0, 0), cursor_halo)
    canvas.paste(Image.new("RGBA", (BIG, BIG), (255, 255, 255, 245)), (0, 0), block)

    return canvas.resize((SIZE, SIZE), Image.LANCZOS)


def draw_layers():
    """The same icon as the layers Icon Composer takes (see bundle.sh): a
    background that fills the whole square, and the C and the cursor each by
    itself, on nothing. The system cuts the shape and adds the light and the
    glass, so none of that is drawn here."""
    body = gradient((BIG, BIG), (46, 52, 84, 255), (12, 14, 24, 255), 90)
    glow = Image.new("RGBA", (BIG, BIG), (0, 0, 0, 0))
    cx, cy, r = 600 * SCALE, 470 * SCALE, 330 * SCALE
    ImageDraw.Draw(glow).ellipse([cx - r, cy - r, cx + r, cy + r], fill=(90, 120, 255, 120))
    background = Image.alpha_composite(body, glow.filter(ImageFilter.GaussianBlur(150 * SCALE)))

    letter, block = centred_glyph()
    fill = gradient((BIG, BIG), (255, 255, 255, 255), (150, 190, 255, 255), 55)
    c = Image.new("RGBA", (BIG, BIG), (0, 0, 0, 0))
    c.paste(fill, (0, 0), letter)
    cursor = Image.new("RGBA", (BIG, BIG), (0, 0, 0, 0))
    cursor.paste(Image.new("RGBA", (BIG, BIG), (255, 255, 255, 255)), (0, 0), block)
    return [
        (name, layer.resize((SIZE, SIZE), Image.LANCZOS))
        for name, layer in (("background", background), ("letter", c), ("cursor", cursor))
    ]


def main():
    if "--layers" in sys.argv[1:]:
        folder = os.path.join(HERE, "layers")
        os.makedirs(folder, exist_ok=True)
        for name, layer in draw_layers():
            layer.save(os.path.join(folder, name + ".png"))
            print("wrote", os.path.join(folder, name + ".png"))
        return
    icon = draw_icon()
    icon.save(os.path.join(HERE, "AppIcon-1024.png"))

    iconset = os.path.join(HERE, "AppIcon.iconset")
    shutil.rmtree(iconset, ignore_errors=True)
    os.makedirs(iconset)
    for points in (16, 32, 128, 256, 512):
        for factor in (1, 2):
            pixels = points * factor
            name = f"icon_{points}x{points}{'@2x' if factor == 2 else ''}.png"
            icon.resize((pixels, pixels), Image.LANCZOS).save(os.path.join(iconset, name))
    try:
        subprocess.run(
            ["iconutil", "-c", "icns", iconset, "-o", os.path.join(HERE, "AppIcon.icns")],
            check=True,
        )
    finally:
        shutil.rmtree(iconset, ignore_errors=True)
    print("wrote", os.path.join(HERE, "AppIcon.icns"))


if __name__ == "__main__":
    sys.exit(main())
