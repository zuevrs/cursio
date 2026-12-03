#!/usr/bin/env python3
"""Checks of the picture behind the two icons of the disk image, read back from the PNG files that are kept in the repository.

    python3 release/dmg/background_test.py

What is asserted is what the window of the image depends on: both files are the size in layout.json (the 2x one twice it, with the dpi that
tells a viewer so), neither has an alpha channel (Finder would show the desktop through it), the files are what the generator draws now, the
picture differs from the ground only inside the arrow's box, which stands between the two places and clear of both (and the check that holds an
image to that, `write_look.stray_ink`, finds a mark put anywhere else and passes the picture as it is), the edge of the picture is the layout's
ground (so that a window that is made larger shows no seam), and a name drawn the way Finder writes one on a window that has a picture (dark) reads at 4.5 : 1 or better on
the worst pixel of its band, which is the contrast WCAG asks of normal text. The image holds the app and a link to drag it onto, and the table says so.
"""
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import make_background as mb  # noqa: E402
import pngio  # noqa: E402
import raster  # noqa: E402
import write_look  # noqa: E402

# The colour Finder draws a name in on a window that has a picture: near black, in Light and in Dark.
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

    def test_the_pictures_are_what_the_generator_draws(self):
        # Each file is exactly what the generator draws, which is the ground and the arrow. A file drawn with something else, or one that the
        # generator has outgrown, is stale: run make_background.py.
        for name, scale in FILES:
            width, height, rgba = pngio.read(os.path.join(HERE, name))
            bare = b"".join(mb.background(scale, self.spec).rows())
            for k in range(3):
                got, want = rgba[k::4], bare[k::3]
                if got != want:
                    at = next(i for i, (a, b) in enumerate(zip(got, want)) if a != b)
                    self.fail("%s: something other than what the generator draws is at (%d, %d), channel %d is %d and the generator has %d: run make_background.py"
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

    def test_the_image_has_the_app_and_the_link_to_drag_it_onto(self):
        # The image holds the app and a link named Applications and nothing else, so the layout has those two places, the app to the left of the
        # link (the arrow between them points from the one to the other).
        self.assertEqual(sorted(self.spec["items"]), ["Applications", "Cursio.app"])
        self.assertLess(mb.the_app(self.spec)["x"], mb.the_folder(self.spec)["x"])

    def test_the_arrow_stands_between_the_two_places_clear_of_both(self):
        left, top, right, bottom = mb.arrow_box(self.spec)
        window = self.spec["window"]
        self.assertGreaterEqual(top, 0)
        self.assertLessEqual(bottom, window["height"])
        # Finder draws each icon and its name on the picture, so the arrow's box is not to meet either zone.
        app_zone = mb.label_zone(self.spec, mb.the_app(self.spec))
        folder_zone = mb.label_zone(self.spec, mb.the_folder(self.spec))
        self.assertGreater(left, app_zone[2], "the arrow's box reaches into the app's place")
        self.assertLess(right, folder_zone[0], "the arrow's box reaches into the folder's place")

    def test_only_the_arrow_differs_from_the_ground(self):
        # The generator keeps to the box that layout.json gives the arrow, and the check that holds an image to it finds nothing in the pictures.
        for name, scale in FILES:
            width, height, rgba = pngio.read(os.path.join(HERE, name))
            self.assertIsNone(write_look.stray_ink(self.spec, width, height, rgba, scale), name)
            ground = [round(v * 255) for v in mb.ground(self.spec)]
            left, top, right, bottom = [int(v * scale) for v in mb.arrow_box(self.spec)]
            drawn = 0
            for x, y, r, g, b in zone_pixels(rgba, width, scale, (0, 0, self.spec["window"]["width"], self.spec["window"]["height"])):
                if max(abs(r - ground[0]), abs(g - ground[1]), abs(b - ground[2])) > 1:
                    drawn += 1
                    self.assertTrue(left <= x < right and top <= y < bottom, "%s: the arrow is drawn outside its box at (%d, %d)" % (name, x, y))
            self.assertGreater(drawn, 0, name + " has no arrow in it")

    def test_a_mark_anywhere_else_is_found_and_the_arrow_is_not(self):
        # The measure of the check itself: a dark mark (a word is many of them) outside the arrow's box, inside it, or in the margin of the window
        # is stray ink; the arrow's own colour inside the box, in any share, is not, and the same colour outside the box is.
        scale = 1
        width, height = self.spec["window"]["width"], self.spec["window"]["height"]
        left, top, right, bottom = mb.arrow_box(self.spec)

        def picture(draw):
            cv = mb.background(scale, self.spec)
            draw(cv)
            return cv.w, cv.h, b"".join(_rgba(row) for row in cv.rows())

        def _rgba(row):
            out = bytearray()
            for i in range(0, len(row), 3):
                out += row[i:i + 3] + b"\xff"
            return bytes(out)

        dark = (0.1, 0.1, 0.1)
        arrow = mb.accent(self.spec)
        cases = [
            ("a word's stroke under the app", lambda cv: cv.segment(120, 290, 160, 290, 2.0, dark), True),
            ("a word's stroke in the top margin", lambda cv: cv.segment(250, 60, 410, 60, 2.0, dark), True),
            ("a dark mark inside the arrow's box", lambda cv: cv.segment(270, 175, 290, 175, 2.0, dark), True),
            ("a grey mark on the first pixel of the picture", lambda cv: cv.blend(0, 0, (0.5, 0.5, 0.5), 1.0), True),
            ("the arrow's colour outside its box", lambda cv: cv.segment(120, 290, 160, 290, 2.0, arrow), True),
            ("the arrow's colour, faint, inside its box", lambda cv: cv.segment(270, 180, 290, 180, 2.0, arrow, 0.3), False),
            ("nothing added", lambda cv: None, False),
        ]
        for what, draw, stray in cases:
            w, h, rgba = picture(draw)
            found = write_look.stray_ink(self.spec, w, h, rgba, scale)
            self.assertEqual(found is not None, stray, "%s: stray_ink said %s" % (what, found))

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
