#!/usr/bin/env python3
"""Checks of the picture behind the icon of the disk image, read back from the PNG files that are kept in the repository.

    python3 release/dmg/background_test.py

What is asserted is what the installer window depends on: both files are the size in layout.json (the 2x one twice it, with the dpi that
tells a viewer so), neither has an alpha channel (Finder would show the desktop through it), the files are what the generator draws now (the
ground and the glow round the icon, and no word: the window holds the app and nothing to read), the edge of the picture is the layout's ground
(so that a window that is made larger shows no seam), and a name drawn in the colour of the system's text reads at 4.5 : 1 or better on the
worst pixel of its band, which is the contrast WCAG asks of normal text. The image holds one icon and no Applications to drag onto.
"""
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import make_background as mb  # noqa: E402
import pngio  # noqa: E402
import raster  # noqa: E402

# The colour Finder draws a name in on a light window: the system's text, which is near black.
LABEL = (0.11, 0.11, 0.12)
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

    def test_the_pictures_are_the_ground_and_its_glow_alone(self):
        # The window holds the app and nothing to read: each file is exactly what the generator draws, which is the ground and the glow round the
        # icon and no word anywhere. A file drawn with words, or one that the generator has outgrown, is stale: run make_background.py.
        for name, scale in FILES:
            width, height, rgba = pngio.read(os.path.join(HERE, name))
            bare = b"".join(mb.background(scale, self.spec).rows())
            for k in range(3):
                got, want = rgba[k::4], bare[k::3]
                if got != want:
                    at = next(i for i, (a, b) in enumerate(zip(got, want)) if a != b)
                    self.fail("%s: something other than the ground and its glow is drawn at (%d, %d), channel %d is %d and the bare ground has %d: run make_background.py"
                              % (name, at % width, at // width, k, got[at], want[at]))

    # Mended: this was the test that white names read on the dark ground; the ground is light now and the names Finder draws on it are dark.
    def test_names_read_on_the_picture(self):
        for name, scale in FILES:
            width, height, rgba = pngio.read(os.path.join(HERE, name))
            for item_name, item in self.spec["items"].items():
                x0, y0, x1, y1 = mb.label_zone(self.spec, item)
                band = (x0, item["y"] + self.spec["icon_size"] / 2.0, x1, y1)
                worst = min(raster.contrast(LABEL, (r / 255.0, g / 255.0, b / 255.0))
                            for _x, _y, r, g, b in zone_pixels(rgba, width, scale, band))
                self.assertGreaterEqual(worst, 4.5, "%s: the name of %s would read at only %.2f : 1" % (name, item_name, worst))

    def test_the_contrast_test_would_fail_on_a_dark_picture(self):
        # The measure itself: a dark name on a mid grey is under 4.5 : 1, on the ground of the picture it is far over.
        self.assertLess(raster.contrast(LABEL, (0.4, 0.4, 0.4)), 4.5)
        self.assertGreater(raster.contrast(LABEL, mb.ground(self.spec)), 15.0)

    def test_the_image_has_one_icon_and_no_applications_to_drag_onto(self):
        # Mended to the new fact: the image holds the app alone, with no note beside it, so the layout has the one place.
        self.assertEqual(sorted(self.spec["items"]), ["Cursio.app"])
        self.assertNotIn("Applications", self.spec["items"])

    def test_the_edge_of_the_picture_is_the_ground(self):
        # Where the picture ends, Finder shows the ground colour of the window: the two must be one colour, or a window made larger shows a seam.
        want = [round(v * 255) for v in mb.ground(self.spec)]
        for name, scale in FILES:
            width, height, rgba = pngio.read(os.path.join(HERE, name))
            edge = [(x, y) for x in range(width) for y in (0, height - 1)] + [(x, y) for y in range(height) for x in (0, width - 1)]
            worst = max(abs(rgba[4 * (y * width + x) + k] - want[k]) for x, y in edge for k in range(3))
            self.assertLessEqual(worst, 1, "%s: its edge is not the ground colour (by %d of 255)" % (name, worst))


if __name__ == "__main__":
    unittest.main(verbosity=2)
