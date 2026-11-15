#!/usr/bin/env python3
"""Checks of the picture behind the icons of the disk image, read back from the PNG files that are kept in the repository.

    python3 release/dmg/background_test.py

What is asserted is what the installer window depends on: both files are the size in layout.json (the 2x one twice it, with the dpi that
tells a viewer so), neither has an alpha channel (Finder would show the desktop through it), the places of the icons and the bands where
Finder writes their names carry nothing but the bare ground (the art keeps them clear), and a name drawn there in white reads at 4.5 : 1 or
better on the worst pixel of its band, which is the contrast WCAG asks of normal text.
"""
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import make_background as mb  # noqa: E402
import pngio  # noqa: E402
import raster  # noqa: E402

WHITE = (1.0, 1.0, 1.0)
FILES = (("background.png", 1), ("background@2x.png", 2))


def zone_pixels(rgba, width, scale, box):
    """Every pixel of a box given in points, as (x, y, r, g, b) with colours in 0..255."""
    x0, y0, x1, y1 = [int(round(v * scale)) for v in box]
    for y in range(max(y0, 0), y1):
        for x in range(max(x0, 0), min(x1, width)):
            i = 4 * (y * width + x)
            yield x, y, rgba[i], rgba[i + 1], rgba[i + 2]


class Picture(unittest.TestCase):
    def setUp(self):
        self.spec = mb.layout()

    def test_sizes_dpi_and_no_alpha(self):
        window = self.spec["window"]
        for name, scale in FILES:
            path = os.path.join(HERE, name)
            width, height, depth, kind = pngio.info(path)
            self.assertEqual((width, height), (window["width"] * scale, window["height"] * scale), name)
            self.assertEqual((depth, kind), (8, 2), name + " must be 8 bit RGB with no alpha")
            self.assertAlmostEqual(pngio.dpi_of(path), 72.0 * scale, delta=0.5, msg=name + " must say its dpi")

    def test_every_icon_and_name_fits_in_the_window(self):
        window = self.spec["window"]
        # Finder's title bar is 28 points; a taller one (a newer system) would take a few points off the bottom of the content, so nothing
        # that matters stands in the last 6.
        visible = window["height"] - 6
        for name, item in self.spec["items"].items():
            x0, y0, x1, y1 = mb.label_zone(self.spec, item)
            self.assertGreaterEqual(x0, 0, name)
            self.assertLessEqual(x1, window["width"], name)
            self.assertGreaterEqual(y0, 0, name)
            self.assertLessEqual(y1, visible, name + ": its name would fall below the window")

    def test_the_art_keeps_the_places_clear(self):
        # Inside each icon's box and the band of its name the picture is exactly the bare ground, so the icon and its name stand on it as drawn.
        for name, scale in FILES:
            width, height, rgba = pngio.read(os.path.join(HERE, name))
            bare = mb.bare_ground(scale, self.spec).rows()
            for item_name, item in self.spec["items"].items():
                worst = 0
                for x, y, r, g, b in zone_pixels(rgba, width, scale, mb.label_zone(self.spec, item)):
                    row = bare[y]
                    worst = max(worst, abs(r - row[3 * x]), abs(g - row[3 * x + 1]), abs(b - row[3 * x + 2]))
                self.assertEqual(worst, 0, "%s: something is drawn at the place of %s (by %d of 255)" % (name, item_name, worst))

    def test_white_names_read_on_the_picture(self):
        for name, scale in FILES:
            width, height, rgba = pngio.read(os.path.join(HERE, name))
            for item_name, item in self.spec["items"].items():
                x0, y0, x1, y1 = mb.label_zone(self.spec, item)
                band = (x0, item["y"] + self.spec["icon_size"] / 2.0, x1, y1)
                worst = min(raster.contrast(WHITE, (r / 255.0, g / 255.0, b / 255.0))
                            for _x, _y, r, g, b in zone_pixels(rgba, width, scale, band))
                self.assertGreaterEqual(worst, 4.5, "%s: the name of %s would read at only %.2f : 1" % (name, item_name, worst))

    def test_the_contrast_test_would_fail_on_a_light_picture(self):
        # The measure itself: white on a mid grey is under 4.5 : 1, on the ground of the picture it is far over.
        self.assertLess(raster.contrast(WHITE, (0.6, 0.6, 0.6)), 4.5)
        self.assertGreater(raster.contrast(WHITE, mb.GROUND), 15.0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
