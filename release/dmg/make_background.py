#!/usr/bin/env python3
"""Draws the picture behind the icons of the disk image, and a preview of the window that Finder makes of it.

    python3 release/dmg/make_background.py             writes background.png (660 x 400), background@2x.png (1320 x 800) and readme_icon.icns beside this file
    python3 release/dmg/make_background.py --preview   also writes preview.png: a Finder window with the picture, the icons and their labels
    python3 release/dmg/make_background.py --preview-only   draws only the preview, from the background@2x.png that is there

A developer runs this when the look changes; the PNGs are kept in the repository, so a release needs neither this script nor any library. It
needs only Python 3 and, for the text, the system font of macOS (SF, the font of Finder's own labels). Each size is drawn at its own size,
not scaled from the other, and the 2x file carries a dpi of 144 so that a viewer reads both as a 660 x 400 point picture.

The places of the icons are in layout.json and nowhere else: the picture keeps their places and their labels clear (Finder draws them on it, in the
text colour of the window: white, on this dark ground), and release/make_dmg.sh writes the same places into the image's .DS_Store.

What is drawn, and from where it comes: the ground is the dark ground of Cursio Dark (src/theme.rs, `bg` 131313) with a soft glow of its accent
(7aa2f7) between the icons and a dot grid as faint as a texture; the arrow is a line of dots and a head of dots, the lattice of the loader that
the app shows while an agent works (the nine dots of widgets::dot_grid); the quiet drawings in the corners are the creature of the app icon
(icon/art), at a few per cent of its own colours. Nothing is taken from another application or a stock picture.
"""
import json
import math
import os
import struct
import sys
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)

import fileicon  # noqa: E402
import pngio  # noqa: E402
import raster  # noqa: E402
from raster import Canvas, hex_colour, mix  # noqa: E402

LAYOUT = os.path.join(HERE, "layout.json")
FONTS = ["/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/Helvetica.ttc", "/System/Library/Fonts/Supplemental/Arial.ttf"]

# The colours of Cursio Dark (src/theme.rs, `dark()`): the pane's ground, the text, the accent.
GROUND = hex_colour("131313")
TEXT = hex_colour("f2f2f2")
ACCENT = hex_colour("7aa2f7")
HEADLINE = "Drag Cursio into Applications"
# How far under an icon's box the name that Finder writes there reaches: one line of 13 points and its margin.
LABEL_BAND = 24


def layout():
    with open(LAYOUT) as handle:
        return json.load(handle)


def font():
    for path in FONTS:
        if os.path.exists(path):
            return raster.Font(path)
    raise SystemExit("make_background.py: no system font was found (SFNS.ttf, Helvetica.ttc or Arial.ttf)")


def label_zone(spec, item):
    """The rectangle, in points, where Finder draws an icon and its label: the icon's box and the band under it that holds the name."""
    half = spec["icon_size"] / 2.0
    return (item["x"] - max(half, 76), item["y"] - half, item["x"] + max(half, 76), item["y"] + half + LABEL_BAND)


def keep_clear(spec, x, y):
    """How far (in points) the point is from every icon's box and label: the faint things of the picture fade out as they come near."""
    nearest = 1e9
    for item in spec["items"].values():
        x0, y0, x1, y1 = label_zone(spec, item)
        dx = max(x0 - x, 0.0, x - x1)
        dy = max(y0 - y, 0.0, y - y1)
        nearest = min(nearest, math.hypot(dx, dy))
    return nearest


def smooth(edge0, edge1, v):
    t = raster.clamp01((v - edge0) / (edge1 - edge0))
    return t * t * (3.0 - 2.0 * t)


def draw_ground(cv, s, spec):
    """The dark ground, a glow of the accent between the icons, and the edges a little darker: one pass over every pixel."""
    w, h = cv.w, cv.h
    cx, cy = spec["window"]["width"] / 2.0 * s, (the_two(spec)[0]["y"] + 2.0) * s
    glow_r = 270.0 * s
    half_diag = math.hypot(w / 2.0, h / 2.0)
    gr, gg, gb = GROUND
    ar, ag, ab = ACCENT
    p = cv.px
    for y in range(h):
        dy = y + 0.5 - cy
        vy = (y + 0.5 - h / 2.0)
        for x in range(w):
            t = math.hypot(x + 0.5 - cx, dy) / glow_r
            glow = (1.0 - t) ** 2 * 0.072 if t < 1.0 else 0.0
            edge = math.hypot(x + 0.5 - w / 2.0, vy) / half_diag
            dark = 1.0 - 0.38 * smooth(0.45, 1.05, edge)
            j = 3 * (y * w + x)
            p[j] = gr * dark + ar * glow
            p[j + 1] = gg * dark + ag * glow
            p[j + 2] = gb * dark + ab * glow


def draw_dot_grid(cv, s, spec):
    """The dot grid as a texture: a dot every 20 points, a tenth of white at most, gone near the icons and their labels."""
    step = 20.0
    width, height = spec["window"]["width"], spec["window"]["height"]
    y = step / 2.0
    while y < height:
        x = step / 2.0
        while x < width:
            fade = smooth(18.0, 56.0, keep_clear(spec, x, y))
            if fade > 0.01:
                cv.disc(x * s, y * s, 0.85 * s, TEXT, 0.085 * fade)
            x += step
        y += step


def fit_image(art, scale):
    """An image (w, h, rgba), averaged down by whole boxes so that drawing it at `scale` does not alias; returns (rgba, w, h, scale_to_use)."""
    iw, ih, rgba = art
    factor = max(1, int(1.0 / scale))
    if factor > 1:
        iw, ih, rgba = raster.downscale(rgba, iw, ih, factor)
    return rgba, iw, ih, scale * factor


def draw_creatures(cv, s, art):
    """Two quiet drawings of the creature in the corners, a few per cent of its colours, looking in at the icons."""
    for (x, y, height, turn, opacity) in ((622.0, 56.0, 190.0, -0.30, 0.075), (40.0, 366.0, 120.0, 0.22, 0.06)):
        scale = height * s / art[1]
        rgba, iw, ih, k = fit_image(art, scale)
        cv.image(rgba, iw, ih, x * s, y * s, k, turn, opacity)


def the_two(spec):
    """The app and the Applications link: the two places the arrow goes between."""
    return spec["items"]["Cursio.app"], spec["items"]["Applications"]


def draw_arrow(cv, s, spec):
    """A line of dots that grow brighter towards a head made of dots: the lattice of the loader, in the accent."""
    left, right = the_two(spec)
    half = spec["icon_size"] / 2.0
    y = left["y"] * s
    step = 11.0 * s
    tip = (right["x"] - half - 28.0) * s
    radius = 2.7 * s
    # The line: dots from the left, each brighter than the one before.
    first = (left["x"] + half + 18.0) * s
    n = int(round((tip - first) / step))
    for k in range(n + 1):
        x = first + k * step
        t = k / float(n)
        cv.disc(x, y, radius * 2.6, ACCENT, 0.05 * t)
        cv.disc(x, y, radius * (0.62 + 0.38 * t), ACCENT, 0.22 + 0.78 * t)
    # The head: two more rows of dots going back from the tip, on the same lattice.
    for back in (1, 2, 3):
        for side in (-1, 1):
            x, yy = tip - back * step, y + side * back * step
            cv.disc(x, yy, radius * 2.6, ACCENT, 0.05)
            cv.disc(x, yy, radius, ACCENT, 1.0)


def draw_headline(cv, s, spec, f):
    size = 15.0 * s
    width = f.measure(HEADLINE, size, 0.2 * s)
    cv.text(f, HEADLINE, (spec["window"]["width"] * s - width) / 2.0, 68.0 * s, size, mix(GROUND, TEXT, 0.62), 1.0, 0.2 * s)


def bare_ground(s, spec):
    """The picture with nothing drawn on it but the ground: what the places of the icons and their names must still show."""
    cv = Canvas(spec["window"]["width"] * s, spec["window"]["height"] * s, GROUND)
    draw_ground(cv, s, spec)
    return cv


def background(s, art, f):
    spec = layout()
    cv = bare_ground(s, spec)
    draw_dot_grid(cv, s, spec)
    draw_creatures(cv, s, art)
    draw_arrow(cv, s, spec)
    draw_headline(cv, s, spec, f)
    return cv


# -- the preview -------------------------------------------------------------------------------------------------------------------------

def app_icon():
    """The largest picture in icon/AppIcon.icns (the icon of the app), as (w, h, rgba)."""
    with open(os.path.join(ROOT, "icon", "AppIcon.icns"), "rb") as handle:
        data = handle.read()
    pos, best = 8, None
    while pos + 8 <= len(data):
        kind, length = struct.unpack(">4sI", data[pos:pos + 8])
        body = data[pos + 8:pos + length]
        if body[:8] == pngio.SIGNATURE:
            if best is None or len(body) > len(best):
                best = body
        pos += length
    tmp = os.path.join(os.environ.get("TMPDIR", "/tmp"), "cursio-appicon-%d.png" % os.getpid())
    with open(tmp, "wb") as handle:
        handle.write(best)
    try:
        return pngio.read(tmp)
    finally:
        os.remove(tmp)


def folder_icon(cv, cx, cy, size):
    """The blue folder of Applications: a back panel with its tab, a front panel, a quiet A on it, and the small arrow of a link."""
    k = size / 128.0
    x0, y0 = cx - 64 * k, cy - 64 * k
    top, bottom = hex_colour("7cc4f8"), hex_colour("3b8ee0")
    back = lambda px, py: mix(hex_colour("56a9ef"), hex_colour("2f7bd0"), raster.clamp01((py - y0) / (128 * k)))
    cv.shadow(x0 + 6 * k, y0 + 36 * k, 116 * k, 84 * k, 10 * k, 10 * k, (0, 0, 0), 0.45)
    cv.round_rect(x0 + 6 * k, y0 + 24 * k, 52 * k, 30 * k, 9 * k, back)
    cv.round_rect(x0 + 6 * k, y0 + 34 * k, 116 * k, 78 * k, 10 * k, back)
    front = lambda px, py: mix(top, bottom, raster.clamp01((py - (y0 + 44 * k)) / (72 * k)))
    cv.round_rect(x0 + 4 * k, y0 + 44 * k, 120 * k, 72 * k, 11 * k, front)
    cv.rim(x0 + 4 * k, y0 + 44 * k, 120 * k, 72 * k, 11 * k, 1.2 * k, (1, 1, 1), 0.30)
    ink = (1, 1, 1)
    mx, my = x0 + 64 * k, y0 + 82 * k
    cv.segment(mx - 15 * k, my + 13 * k, mx, my - 15 * k, 5 * k, ink, 0.55)
    cv.segment(mx + 15 * k, my + 13 * k, mx, my - 15 * k, 5 * k, ink, 0.55)
    cv.segment(mx - 9 * k, my + 4 * k, mx + 9 * k, my + 4 * k, 4.4 * k, ink, 0.55)
    # The link's badge: a white disc with a dark arrow, as Finder puts on an alias.
    bx, by = x0 + 22 * k, y0 + 108 * k
    cv.disc(bx, by + 1 * k, 15 * k, (0, 0, 0), 0.30)
    cv.disc(bx, by, 14 * k, (0.97, 0.97, 0.97))
    cv.segment(bx - 5 * k, by + 5 * k, bx + 5 * k, by - 5 * k, 3.2 * k, (0.1, 0.1, 0.1))
    cv.segment(bx + 5 * k, by - 5 * k, bx + 5 * k, by + 1 * k, 3.2 * k, (0.1, 0.1, 0.1))
    cv.segment(bx + 5 * k, by - 5 * k, bx - 1 * k, by - 5 * k, 3.2 * k, (0.1, 0.1, 0.1))


def readme_glyph(cv, cx, cy, size):
    """The readme as a quiet little page: Finder shows a text file as a large white sheet, which would be the loudest thing in this window, so
    the readme carries an icon of its own (readme_icon.icns): a small dim page with a few lines on the transparent box of an icon of `size`."""
    k = size / 128.0
    w, h, fold = 50 * k, 64 * k, 15 * k
    x0, y0 = cx - w / 2.0, cy - h / 2.0 - 2 * k
    page, edge, shade = hex_colour("2a2a2e"), (1.0, 1.0, 1.0), hex_colour("45454b")
    outline = [(x0, y0), (x0 + w - fold, y0), (x0 + w, y0 + fold), (x0 + w, y0 + h), (x0, y0 + h)]
    cv.polygon(outline, page)
    cv.polygon([(x0 + w - fold, y0), (x0 + w, y0 + fold), (x0 + w - fold, y0 + fold)], shade)
    for (ax, ay), (bx, by) in zip(outline, outline[1:] + outline[:1]):
        cv.segment(ax, ay, bx, by, 1.2 * k, edge, 0.15)
    # A title line in the accent, then lines of text as dim as the rest of the window's furniture.
    for i, (length, colour, opacity) in enumerate(((20, ACCENT, 0.85), (32, TEXT, 0.34), (28, TEXT, 0.34), (32, TEXT, 0.34), (16, TEXT, 0.34))):
        y = y0 + (24 + 8.6 * i) * k
        cv.segment(x0 + 9 * k, y, x0 + (9 + length) * k, y, 2.6 * k, colour, opacity)


def readme_icon():
    """The bytes of readme_icon.icns: the glyph at 128, 256 and 512 pixels on a transparent ground, for a 128 point icon at 1x and 2x."""
    sizes = {}
    for pixels in (128, 256, 512):
        cv = Canvas(pixels, pixels, (0.0, 0.0, 0.0), alpha=True)
        readme_glyph(cv, pixels / 2.0, pixels / 2.0, pixels)
        sizes[pixels] = cv.png(dpi=72 if pixels == 128 else 144)
    return fileicon.icns([("ic07", sizes[128]), ("ic13", sizes[256]), ("ic08", sizes[256]), ("ic14", sizes[512]), ("ic09", sizes[512])])


def preview(f, art_small=None):
    """A Finder window around the 2x picture: what a person sees on opening the image. The picture is the file that is in the image."""
    spec = layout()
    s = 2
    bw, bh, bg_rgba = pngio.read(os.path.join(HERE, "background@2x.png"))
    pad, title = 56 * s, spec["window"].get("title_bar", 28) * s
    visible = spec["window"]["height"] * s
    ww, wh = bw, title + visible
    cv = Canvas(ww + 2 * pad, wh + 2 * pad, (0.0, 0.0, 0.0))
    # The desktop: a soft grey that the dark window stands out from.
    for y in range(cv.h):
        t = y / float(cv.h)
        row = mix(hex_colour("5b5e66"), hex_colour("3a3c42"), t)
        for x in range(cv.w):
            j = 3 * (y * cv.w + x)
            u = abs(x / float(cv.w) - 0.5)
            shade = 1.0 - 0.18 * u * u * 4.0
            cv.px[j], cv.px[j + 1], cv.px[j + 2] = row[0] * shade, row[1] * shade, row[2] * shade
    x0, y0 = pad, pad
    radius = 12 * s
    cv.shadow(x0, y0 + 10 * s, ww, wh, radius, 26 * s, (0, 0, 0), 0.55)
    cv.round_rect(x0, y0, ww, wh, radius, hex_colour("2b2b2d"))
    # The picture, below the title bar. Its two bottom corners follow the window's own round corners: there the window's shape says how much of
    # each pixel is the picture.
    def inside(px, py):
        qx, qy = abs(px - (x0 + ww / 2.0)) - (ww / 2.0 - radius), abs(py - (y0 + wh / 2.0)) - (wh / 2.0 - radius)
        return math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - radius

    for y in range(visible):
        corner = y >= visible - radius - 1
        for x in range(ww):
            i = 4 * (y * bw + x)
            cover = 1.0
            if corner and (x < radius + 1 or x >= ww - radius - 1):
                cover = raster.clamp01(0.5 - inside(x0 + x + 0.5, y0 + title + y + 0.5))
            cv.blend(x0 + x, y0 + title + y, (bg_rgba[i] / 255.0, bg_rgba[i + 1] / 255.0, bg_rgba[i + 2] / 255.0), cover)
    # The title bar: the lights, and the name of the volume.
    bar = lambda px, py: mix(hex_colour("39393c"), hex_colour("2c2c2e"), raster.clamp01((py - y0) / title))
    cv.round_rect(x0, y0, ww, title, radius, bar)
    cv.round_rect(x0, y0 + radius, ww, title - radius, 0.0, bar)
    cv.segment(x0, y0 + title, x0 + ww, y0 + title, 1.0 * s, (0, 0, 0), 0.45)
    for k, colour in enumerate(("ff5f57", "febc2e", "28c840")):
        cv.disc(x0 + (20 + 20 * k) * s, y0 + 14 * s, 6.2 * s, hex_colour(colour))
    name = spec["volume"]
    size = 13.0 * s
    width = f.measure(name, size)
    cv.text(f, name, x0 + (ww - width) / 2.0, y0 + 19.0 * s, size, (0.86, 0.86, 0.88))
    cv.rim(x0, y0, ww, wh, radius, 1.4 * s, (1, 1, 1), 0.16)
    # The icons at their places, and the labels Finder draws under them (white: the window is dark).
    iw, ih, icon = app_icon()
    items = spec["items"]
    size_px = spec["icon_size"] * s
    scale = size_px / iw
    rgba, w2, h2, k = fit_image((iw, ih, icon), scale)
    label = 13.0 * s
    for name, at in items.items():
        cx, cy = x0 + at["x"] * s, y0 + title + at["y"] * s
        if name.endswith(".app"):
            cv.image(rgba, w2, h2, cx, cy, k)
        elif name == "Applications":
            folder_icon(cv, cx, cy, size_px)
        else:
            readme_glyph(cv, cx, cy, size_px)
        # Finder shows an app without its .app.
        shown = name[:-4] if name.endswith(".app") else name
        text_w = f.measure(shown, label)
        cv.text(f, shown, cx - text_w / 2.0, cy + size_px / 2.0 + 16 * s, label, (1, 1, 1))
    return cv


def main(argv):
    f = font()
    want_preview = "--preview" in argv or "--preview-only" in argv
    if "--preview-only" not in argv:
        art = pngio.read(os.path.join(ROOT, "icon", "art", "mascot_dark.png"))
        for scale, name in ((1, "background.png"), (2, "background@2x.png")):
            cv = background(scale, art, f)
            cv.save(os.path.join(HERE, name), dpi=72 * scale)
            print("make_background.py: wrote %s (%d x %d)" % (name, cv.w, cv.h))
        icon = readme_icon()
        with open(os.path.join(HERE, "readme_icon.icns"), "wb") as handle:
            handle.write(icon)
        print("make_background.py: wrote readme_icon.icns (%d bytes)" % len(icon))
    if want_preview:
        cv = preview(f)
        cv.save(os.path.join(HERE, "preview.png"), dpi=144)
        print("make_background.py: wrote preview.png (%d x %d)" % (cv.w, cv.h))


if __name__ == "__main__":
    main(sys.argv[1:])
