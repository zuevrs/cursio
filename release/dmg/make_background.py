#!/usr/bin/env python3
"""Draws the picture behind the icon of the disk image, and a preview of the window that Finder makes of it.

    python3 release/dmg/make_background.py             writes background.png (660 x 400), background@2x.png (1320 x 800) and readme_icon.icns beside this file
    python3 release/dmg/make_background.py --preview   also writes preview.png: a Finder window with the picture, the icon and its label
    python3 release/dmg/make_background.py --preview-only   draws only the preview, from the background@2x.png that is there

A developer runs this when the look changes; the PNGs are kept in the repository, so a release needs neither this script nor any library. It
needs only Python 3 and, for the text, the system font of macOS (SF, the font of Finder's own labels). Each size is drawn at its own size,
not scaled from the other, and the 2x file carries a dpi of 144 so that a viewer reads both as a 660 x 400 point picture.

The window says one thing: there is ONE icon, Cursio, and under it a headline (`Double-click Cursio to open`) and a quiet line that says where macOS
asks once (`macOS asks once: Privacy & Security, Open Anyway`). Opening the app from the image copies it into Applications by itself, so nothing here
is dragged and no folder of Applications stands in the window. The places are in layout.json and nowhere else: the picture keeps the icon's box and
the band of its name clear (Finder draws them on it), and release/make_dmg.sh writes the same places into the image's .DS_Store.

What is drawn: a light ground (layout.json, `ground`), a soft glow of Cursio's one accent (7aa2f7) round the icon that falls off with the
cube of the distance and ends at about three times the half of the icon's plate, and the two lines of words. Finder draws the name under an
icon in the colour of the system's text, and a ground of one fixed colour cannot follow Dark and Light, so the ground is the light one: the name
reads on it in Light, and the headline, which is part of the picture, reads in both. Nothing is taken from another application or a stock picture.
"""
import json
import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)

import fileicon  # noqa: E402
import pngio  # noqa: E402
import raster  # noqa: E402
from raster import Canvas, hex_colour, mix  # noqa: E402

LAYOUT = os.path.join(HERE, "layout.json")
FONTS = ["/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/Helvetica.ttc", "/System/Library/Fonts/Supplemental/Arial.ttf"]

# The colours: the ink of the headline and the quiet grey of the line under it (the system's own two text colours on a light ground; the grey reads
# 5 : 1 on white), and the accent of Cursio Dark (src/theme.rs, `dark()`), the one hue of the glow.
INK = hex_colour("1d1d1f")
QUIET = hex_colour("6e6e73")
ACCENT = hex_colour("7aa2f7")
HEADLINE = "Double-click Cursio to open"
# macOS stops the first open of an app that Apple has not looked at (a build that is not signed and notarized yet), and the person allows it once in Privacy & Security.
# The picture says where before they are stopped. A signed build is not stopped, and the picture has to say something else then (it said `Installs automatically to Applications`).
QUIET_LINE = "macOS asks once: Privacy & Security, Open Anyway"
# The share of the icon's box that its plate fills (the app's icon keeps a clear margin of 100 in 1024 all round it).
PLATE_SHARE = 824.0 / 1024.0
# The glow: this much of the accent at the edge of the plate, none at GLOW_REACH times the half of the plate, and a cube between. The app's icon is a light plate
# on a white ground, so it needs more of the accent round it than a dark icon would to stand out (a quarter of the accent made the icon fade into the window).
GLOW_AT_EDGE = 0.42
GLOW_REACH = 3.1
# Where the words stand, in points under the icon's centre: the headline's middle and the quiet line's middle.
HEADLINE_BELOW = 130.0
QUIET_BELOW = 156.0
HEADLINE_SIZE = 17.0
QUIET_SIZE = 12.0
# The headline is a medium weight and the system font's file holds the regular one: each stroke is drawn a little wider, by this much of the
# type's size to each side.
HEADLINE_BOLD = 0.012
# How far under an icon's box the name that Finder writes there reaches: one line of 12 points and its margin.
LABEL_BAND = 24
# The readme's page is drawn this much larger than the 50 x 64 it was designed at in a box of 128: a page that fills little of its box leaves the name that Finder
# writes under it far below the page, and the two read as separate things.
README_GLYPH_SCALE = 1.25


def layout():
    with open(LAYOUT) as handle:
        return json.load(handle)


def ground(spec=None):
    return hex_colour((spec or layout())["ground"])


def font():
    for path in FONTS:
        if os.path.exists(path):
            return raster.Font(path)
    raise SystemExit("make_background.py: no system font was found (SFNS.ttf, Helvetica.ttc or Arial.ttf)")


def label_zone(spec, item):
    """The rectangle, in points, where Finder draws an icon and its label: the icon's box and the band under it that holds the name."""
    half = spec["icon_size"] / 2.0
    return (item["x"] - max(half, 76), item["y"] - half, item["x"] + max(half, 76), item["y"] + half + LABEL_BAND)


def glow_at(distance, plate_half):
    """How much of the accent lies `distance` points from the icon's centre: a cube that is GLOW_AT_EDGE at the edge of the plate and gone at GLOW_REACH times it."""
    reach = GLOW_REACH * plate_half
    if distance >= reach:
        return 0.0
    top = GLOW_AT_EDGE / (1.0 - 1.0 / GLOW_REACH) ** 3
    return top * (1.0 - distance / reach) ** 3


def the_app(spec):
    return spec["items"]["Cursio.app"]


def draw_ground(cv, s, spec):
    """The light ground and the glow round the icon: one pass over the pixels the glow reaches."""
    at = the_app(spec)
    plate_half = spec["icon_size"] * PLATE_SHARE / 2.0
    cx, cy = at["x"] * s, at["y"] * s
    reach = GLOW_REACH * plate_half * s
    x0, y0 = max(0, int(cx - reach)), max(0, int(cy - reach))
    x1, y1 = min(cv.w, int(cx + reach) + 1), min(cv.h, int(cy + reach) + 1)
    base = ground(spec)
    p = cv.px
    for y in range(y0, y1):
        for x in range(x0, x1):
            glow = glow_at(math.hypot(x + 0.5 - cx, y + 0.5 - cy) / s, plate_half)
            if glow > 0.0:
                j = 3 * (y * cv.w + x)
                for k in range(3):
                    p[j + k] = base[k] + (ACCENT[k] - base[k]) * glow


def draw_text(cv, s, spec, f, string, middle, size, colour, bold=0.0):
    """One line of words, centred across the window, whose middle (the middle of the capitals) is `middle` points from the top."""
    px = size * s
    width = f.measure(string, px)
    x = (spec["window"]["width"] * s - width) / 2.0
    baseline = (middle + 0.35 * size) * s
    # Wider strokes: the same words laid again a hair to each side and above and below.
    nudge = bold * px
    for dx, dy in ((0.0, 0.0), (nudge, 0.0), (-nudge, 0.0), (0.0, nudge), (0.0, -nudge)) if bold else ((0.0, 0.0),):
        cv.text(f, string, x + dx, baseline + dy, px, colour)


def draw_words(cv, s, spec, f):
    at = the_app(spec)
    draw_text(cv, s, spec, f, HEADLINE, at["y"] + HEADLINE_BELOW, HEADLINE_SIZE, INK, HEADLINE_BOLD)
    draw_text(cv, s, spec, f, QUIET_LINE, at["y"] + QUIET_BELOW, QUIET_SIZE, QUIET)


def bare_ground(s, spec):
    """The picture with nothing drawn on it but the ground and its glow: what the places of the icons and their names must still show."""
    cv = Canvas(spec["window"]["width"] * s, spec["window"]["height"] * s, ground(spec))
    draw_ground(cv, s, spec)
    return cv


def background(s, f):
    spec = layout()
    cv = bare_ground(s, spec)
    draw_words(cv, s, spec, f)
    return cv


# -- the preview -------------------------------------------------------------------------------------------------------------------------

def fit_image(art, scale):
    """An image (w, h, rgba), averaged down by whole boxes so that drawing it at `scale` does not alias; returns (rgba, w, h, scale_to_use)."""
    iw, ih, rgba = art
    factor = max(1, int(1.0 / scale))
    if factor > 1:
        iw, ih, rgba = raster.downscale(rgba, iw, ih, factor)
    return rgba, iw, ih, scale * factor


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


def readme_glyph(cv, cx, cy, size):
    """The readme as a quiet little page: Finder shows a text file as a large white sheet, which on this ground would be the loudest thing in the
    window, so the readme carries an icon of its own (readme_icon.icns): a small pale page with a few lines on the transparent box of an icon of `size`."""
    k = size / 128.0 * README_GLYPH_SCALE
    w, h, fold = 50 * k, 64 * k, 15 * k
    x0, y0 = cx - w / 2.0, cy - h / 2.0 - 2 * k
    page, edge, shade = hex_colour("f4f4f6"), hex_colour("c9c9ce"), hex_colour("dcdce1")
    outline = [(x0, y0), (x0 + w - fold, y0), (x0 + w, y0 + fold), (x0 + w, y0 + h), (x0, y0 + h)]
    cv.shadow(x0, y0 + 2 * k, w, h, 3 * k, 5 * k, (0, 0, 0), 0.16)
    cv.polygon(outline, page)
    cv.polygon([(x0 + w - fold, y0), (x0 + w, y0 + fold), (x0 + w - fold, y0 + fold)], shade)
    for (ax, ay), (bx, by) in zip(outline, outline[1:] + outline[:1]):
        cv.segment(ax, ay, bx, by, 1.2 * k, edge, 0.9)
    # A title line in the accent, then lines of text as pale as the rest of the page.
    for i, (length, colour, opacity) in enumerate(((20, ACCENT, 0.85), (32, QUIET, 0.30), (28, QUIET, 0.30), (32, QUIET, 0.30), (16, QUIET, 0.30))):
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


def preview(f):
    """A Finder window around the 2x picture, in Light: what a person sees on opening the image. The picture is the file that is in the image; the
    window around it and the labels are drawn as Finder draws them, as near as a drawing gets."""
    spec = layout()
    s = 2
    bw, bh, bg_rgba = pngio.read(os.path.join(HERE, "background@2x.png"))
    pad, title = 56 * s, spec["window"].get("title_bar", 28) * s
    visible = spec["window"]["height"] * s
    ww, wh = bw, title + visible
    cv = Canvas(ww + 2 * pad, wh + 2 * pad, (0.0, 0.0, 0.0))
    # The desktop: a soft blue-grey that the pale window stands out from.
    for y in range(cv.h):
        t = y / float(cv.h)
        row = mix(hex_colour("8da2c4"), hex_colour("5d6f93"), t)
        for x in range(cv.w):
            j = 3 * (y * cv.w + x)
            u = abs(x / float(cv.w) - 0.5)
            shade = 1.0 - 0.14 * u * u * 4.0
            cv.px[j], cv.px[j + 1], cv.px[j + 2] = row[0] * shade, row[1] * shade, row[2] * shade
    x0, y0 = pad, pad
    radius = 12 * s
    cv.shadow(x0, y0 + 10 * s, ww, wh, radius, 26 * s, (0, 0, 0), 0.40)
    cv.round_rect(x0, y0, ww, wh, radius, hex_colour("ececec"))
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
    bar = lambda px, py: mix(hex_colour("ebebeb"), hex_colour("d9d9d9"), raster.clamp01((py - y0) / title))
    cv.round_rect(x0, y0, ww, title, radius, bar)
    cv.round_rect(x0, y0 + radius, ww, title - radius, 0.0, bar)
    cv.segment(x0, y0 + title, x0 + ww, y0 + title, 1.0 * s, (0, 0, 0), 0.18)
    for k, colour in enumerate(("ff5f57", "febc2e", "28c840")):
        cv.disc(x0 + (20 + 20 * k) * s, y0 + 14 * s, 6.2 * s, hex_colour(colour))
    name = spec["volume"]
    size = 13.0 * s
    width = f.measure(name, size)
    cv.text(f, name, x0 + (ww - width) / 2.0, y0 + 19.0 * s, size, (0.27, 0.27, 0.28))
    cv.rim(x0, y0, ww, wh, radius, 1.2 * s, (0, 0, 0), 0.22)
    # The icons at their places, and the labels Finder draws under them (the system's text colour: dark, in Light).
    iw, ih, icon = app_icon()
    size_px = spec["icon_size"] * s
    scale = size_px / iw
    rgba, w2, h2, k = fit_image((iw, ih, icon), scale)
    label = spec["text_size"] * s
    for item, at in spec["items"].items():
        cx, cy = x0 + at["x"] * s, y0 + title + at["y"] * s
        if item.endswith(".app"):
            cv.image(rgba, w2, h2, cx, cy, k)
        else:
            readme_glyph(cv, cx, cy, size_px)
        # Finder shows an app without its .app, and the readme without its extension (write_look.py asks it to, for each item that has an icon of its own).
        shown = item[:-4] if item.endswith(".app") else (os.path.splitext(item)[0] if item in spec.get("icons", {}) else item)
        text_w = f.measure(shown, label)
        cv.text(f, shown, cx - text_w / 2.0, cy + size_px / 2.0 + 15 * s, label, (0.11, 0.11, 0.12))
    return cv


def main(argv):
    f = font()
    want_preview = "--preview" in argv or "--preview-only" in argv
    if "--preview-only" not in argv:
        for scale, name in ((1, "background.png"), (2, "background@2x.png")):
            cv = background(scale, f)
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
