#!/usr/bin/env python3
"""Checks of the picture behind the icon of the disk image, read back from the PNG files that are kept in the repository.

    python3 release/dmg/background_test.py

What is asserted is what the installer window depends on: both files are the size in layout.json (the 2x one twice it, with the dpi that
tells a viewer so), neither has an alpha channel (Finder would show the desktop through it), the places of the icons and the bands where
Finder writes their names carry nothing but the bare ground and its glow (the words keep them clear), the edge of the picture is the layout's
ground (so that a window that is made larger shows no seam), the words that are drawn are there, and a name drawn in the colour of the
system's text reads at 4.5 : 1 or better on the worst pixel of its band, which is the contrast WCAG asks of normal text. The image holds one
icon and no Applications to drag onto. The readme's icon (readme_icon.icns) is read back as well: it holds the sizes Finder asks for, on a
transparent ground, and it is the one that make_background.py draws now.
"""
import os
import shutil
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import fileicon  # noqa: E402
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
        self.assertEqual(sorted(self.spec["items"]), ["Cursio.app", "Read me first.txt"])
        self.assertNotIn("Applications", self.spec["items"])

    def test_the_edge_of_the_picture_is_the_ground(self):
        # Where the picture ends, Finder shows the ground colour of the window: the two must be one colour, or a window made larger shows a seam.
        want = [round(v * 255) for v in mb.ground(self.spec)]
        for name, scale in FILES:
            width, height, rgba = pngio.read(os.path.join(HERE, name))
            edge = [(x, y) for x in range(width) for y in (0, height - 1)] + [(x, y) for y in range(height) for x in (0, width - 1)]
            worst = max(abs(rgba[4 * (y * width + x) + k] - want[k]) for x, y in edge for k in range(3))
            self.assertLessEqual(worst, 1, "%s: its edge is not the ground colour (by %d of 255)" % (name, worst))

    def test_the_words_are_drawn_where_they_belong(self):
        # The headline and the quiet line are drawn under the icon's band, and the band between the name and the headline is only ground.
        at = self.spec["items"]["Cursio.app"]
        for name, scale in FILES:
            width, height, rgba = pngio.read(os.path.join(HERE, name))
            bare = mb.bare_ground(scale, self.spec).rows()
            for words, below, size in ((mb.HEADLINE, mb.HEADLINE_BELOW, mb.HEADLINE_SIZE), (mb.QUIET_LINE, mb.QUIET_BELOW, mb.QUIET_SIZE)):
                box = (self.spec["window"]["width"] / 2.0 - 40, at["y"] + below - size / 2.0, self.spec["window"]["width"] / 2.0 + 40, at["y"] + below + size / 2.0)
                drawn = sum(1 for x, y, r, g, b in zone_pixels(rgba, width, scale, box)
                            if max(abs(r - bare[y][3 * x]), abs(g - bare[y][3 * x + 1]), abs(b - bare[y][3 * x + 2])) > 40)
                self.assertGreater(drawn, 50 * scale * scale, "%s: %r is not drawn at its place" % (name, words))


class ReadmeIcon(unittest.TestCase):
    def setUp(self):
        with open(os.path.join(HERE, "readme_icon.icns"), "rb") as handle:
            self.kept = fileicon.entries(handle.read())
        self.folder = tempfile.mkdtemp(prefix="cursio-readme-icon.")

    def tearDown(self):
        shutil.rmtree(self.folder)

    def decoded(self, name, data):
        path = os.path.join(self.folder, name)
        with open(path, "wb") as handle:
            handle.write(data)
        return pngio.read(path)

    def test_it_holds_the_sizes_finder_asks_for(self):
        sizes = {kind: self.decoded(kind + ".png", data)[0] for kind, data in self.kept}
        self.assertEqual(sizes, {"ic07": 128, "ic13": 256, "ic08": 256, "ic14": 512, "ic09": 512})

    def test_it_is_a_page_on_a_transparent_ground(self):
        for kind, data in self.kept:
            width, height, rgba = self.decoded(kind + ".png", data)
            self.assertEqual(rgba[3], 0, "%s: the corner shows what is under it" % kind)
            middle = 4 * (height // 2 * width + width // 2)
            self.assertEqual(rgba[middle + 3], 255, "%s: the page is solid" % kind)
            clear = sum(1 for i in range(3, len(rgba), 4) if rgba[i] == 0)
            self.assertGreater(clear, width * height * 0.55, "%s: a quiet icon fills a small part of its box" % kind)

    def test_the_icon_in_the_repository_is_the_one_the_script_draws(self):
        drawn = fileicon.entries(mb.readme_icon())
        self.assertEqual([kind for kind, _ in self.kept], [kind for kind, _ in drawn])
        for (kind, was), (_kind, now) in zip(self.kept, drawn):
            self.assertEqual(self.decoded(kind + "-kept.png", was), self.decoded(kind + "-drawn.png", now), "%s is stale: run make_background.py" % kind)


if __name__ == "__main__":
    unittest.main(verbosity=2)
