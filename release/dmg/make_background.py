#!/usr/bin/env python3
"""Draws the picture behind the two icons of the disk image, and a preview of the window that Finder makes of it.

    python3 release/dmg/make_background.py             writes background.png (660 x 400) and background@2x.png (1320 x 800) beside this file
    python3 release/dmg/make_background.py --preview   also writes preview.png: a Finder window with the picture, the two icons and their names
    python3 release/dmg/make_background.py --preview-only   draws only the preview, from the background@2x.png that is there

A developer runs this when the look changes; the PNGs are kept in the repository, so a release needs neither this script nor any library. It
needs only Python 3 and, for the names in the preview, the system font of macOS (SF, the font of Finder's own labels). Each size is drawn at its
own size, not scaled from the other, and the 2x file carries a dpi of 144 so that a viewer reads both as a 660 x 400 point picture.

The window shows the app, an arrow and the Applications folder, with no word, and the drag is all there is. The app and the folder are not in the
picture: they are the two things in the image (Cursio.app and a link named Applications), and Finder draws each of them, and its name, at the place
layout.json gives it. The picture is the white ground and the arrow between the two places, and the arrow's box (layout.json, `arrow`) is the one
part of the picture that may differ from the ground: write_look.py holds the picture of an image to that, so a word that creeps into it fails the
check of the image. The places are in layout.json and nowhere else; release/make_dmg.sh writes the same places into the image's .DS_Store.

Finder writes the name under an icon dark on a window that has a picture, even in a Dark window (seen on another application's image: dark names on
its dark picture, which nobody can read), so the ground is the light one and the names read on it in Light and in Dark. Nothing is taken from another
application or a stock picture.
"""
import json
import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)

import pngio  # noqa: E402
import raster  # noqa: E402
from raster import Canvas, hex_colour, mix  # noqa: E402

LAYOUT = os.path.join(HERE, "layout.json")
FONTS = ["/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/Helvetica.ttc", "/System/Library/Fonts/Supplemental/Arial.ttf"]

# How far under an icon's box the name that Finder writes there reaches: one line of 12 points and its margin.
LABEL_BAND = 24
# The arrow, in points. The dots start `TRAIL_INSET` inside the left edge of the arrow's box and the head's tip stands `HEAD_INSET` inside the right
# edge (the round end of a stroke needs the room); the dots are `DOT_STEP` apart at most, grow from `DOT_FIRST` to `DOT_LAST` in radius and take
# the accent from `DOT_DIM` of it to the whole of it, so the line arrives at its head. The head is a chevron: two strokes of `HEAD_WIDTH`, each
# `HEAD_BACK` behind the tip and `HEAD_REACH` off the line.
TRAIL_INSET = 7.0
HEAD_INSET = 6.0
DOT_STEP = 12.0
DOT_FIRST, DOT_LAST = 2.0, 3.2
DOT_DIM = 0.45
HEAD_BACK, HEAD_REACH, HEAD_WIDTH = 16.0, 14.0, 3.8
# The empty stretch between the last dot and the head, and the space the head's own strokes take up before it.
TRAIL_ENDS_BEFORE_HEAD = 6.0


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


def accent(spec):
    """The one hue of the picture, which layout.json gives with the arrow: the accent of Cursio Light (src/theme.rs, `light()`)."""
    return hex_colour(spec["arrow"]["colour"])


def the_app(spec):
    return spec["items"]["Cursio.app"]


def the_folder(spec):
    return spec["items"]["Applications"]


def arrow_box(spec):
    """The rectangle, in points, that the arrow is drawn in and the picture may differ from the ground in: (left, top, right, bottom)."""
    a = spec["arrow"]
    return (a["left"], a["y"] - a["reach"], a["right"], a["y"] + a["reach"])


def draw_arrow(cv, s, spec):
    """The arrow between the app and the folder: a line of dots that grow and brighten towards a chevron, in the accent, on the line the two icons
    stand on. It is the same shape at both scales (`s` is points to pixels) and symmetric about that line."""
    a = spec["arrow"]
    colour = accent(spec)
    y = a["y"] * s
    first = (a["left"] + TRAIL_INSET) * s
    tip = (a["right"] - HEAD_INSET) * s
    last = tip - (HEAD_BACK + TRAIL_ENDS_BEFORE_HEAD + DOT_LAST) * s
    n = max(1, int(round((last - first) / (DOT_STEP * s))))
    for k in range(n + 1):
        t = k / float(n)
        radius = (DOT_FIRST + (DOT_LAST - DOT_FIRST) * t) * s
        cv.disc(first + (last - first) * t, y, radius, colour, DOT_DIM + (1.0 - DOT_DIM) * t)
    back, reach, width = HEAD_BACK * s, HEAD_REACH * s, HEAD_WIDTH * s
    cv.segment(tip - back, y - reach, tip, y, width, colour)
    cv.segment(tip - back, y + reach, tip, y, width, colour)


def background(s, spec=None):
    """The picture behind the icons at scale `s`: the ground and the arrow, and nothing else. The window has no words, and the places of the two
    icons and their names stay as bare as the ground round them."""
    spec = spec or layout()
    cv = Canvas(spec["window"]["width"] * s, spec["window"]["height"] * s, ground(spec))
    draw_arrow(cv, s, spec)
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


def folder_icon(cv, cx, cy, size):
    """The blue folder that Finder shows for the link to Applications, as near as a drawing gets: a back panel with its tab, a front panel, a quiet A
    on it, and the small badge of a link in its lower left corner. It is only in the preview; Finder draws the real one."""
    k = size / 128.0
    x0, y0 = cx - 64 * k, cy - 64 * k
    top, bottom = hex_colour("7cc4f8"), hex_colour("3b8ee0")
    back = lambda px, py: mix(hex_colour("56a9ef"), hex_colour("2f7bd0"), raster.clamp01((py - y0) / (128 * k)))
    cv.shadow(x0 + 6 * k, y0 + 36 * k, 116 * k, 84 * k, 10 * k, 10 * k, (0, 0, 0), 0.22)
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
    bx, by = x0 + 22 * k, y0 + 108 * k
    cv.disc(bx, by + 1 * k, 15 * k, (0, 0, 0), 0.30)
    cv.disc(bx, by, 14 * k, (0.97, 0.97, 0.97))
    cv.segment(bx - 5 * k, by + 5 * k, bx + 5 * k, by - 5 * k, 3.2 * k, (0.1, 0.1, 0.1))
    cv.segment(bx + 5 * k, by - 5 * k, bx + 5 * k, by + 1 * k, 3.2 * k, (0.1, 0.1, 0.1))
    cv.segment(bx + 5 * k, by - 5 * k, bx - 1 * k, by - 5 * k, 3.2 * k, (0.1, 0.1, 0.1))


def preview(f):
    """A Finder window around the 2x picture, in Light: what a person sees on opening the image. The picture is the file that is in the image; the
    window around it, the two icons and their names are drawn as Finder draws them, as near as a drawing gets."""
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
    # The two icons at their places, and the name Finder draws under each (dark: that is how it writes a name on a window that has a picture). Finder
    # shows an app without its .app.
    iw, ih, icon = app_icon()
    size_px = spec["icon_size"] * s
    rgba, w2, h2, k = fit_image((iw, ih, icon), size_px / iw)
    label = spec["text_size"] * s
    at = the_app(spec)
    cx, cy = x0 + at["x"] * s, y0 + title + at["y"] * s
    cv.image(rgba, w2, h2, cx, cy, k)
    for shown, centre in (("Cursio", cx), ("Applications", x0 + the_folder(spec)["x"] * s)):
        text_w = f.measure(shown, label)
        cv.text(f, shown, centre - text_w / 2.0, cy + size_px / 2.0 + 15 * s, label, (0.11, 0.11, 0.12))
    there = the_folder(spec)
    folder_icon(cv, x0 + there["x"] * s, y0 + title + there["y"] * s, size_px)
    return cv


def main(argv):
    want_preview = "--preview" in argv or "--preview-only" in argv
    if "--preview-only" not in argv:
        for scale, name in ((1, "background.png"), (2, "background@2x.png")):
            cv = background(scale)
            cv.save(os.path.join(HERE, name), dpi=72 * scale)
            print("make_background.py: wrote %s (%d x %d)" % (name, cv.w, cv.h))
    if want_preview:
        cv = preview(font())
        cv.save(os.path.join(HERE, "preview.png"), dpi=144)
        print("make_background.py: wrote preview.png (%d x %d)" % (cv.w, cv.h))


if __name__ == "__main__":
    main(sys.argv[1:])
