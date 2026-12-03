#!/usr/bin/env python3
"""Checks of the writer of the window's look: the `.DS_Store` store, the alias record, and the three commands of write_look.py.

    python3 release/dmg/look_test.py

Nothing here needs a mounted image: a plain folder stands in for the volume (a file's number on a volume is its inode, which a folder has
as well). A `.DS_Store` that Finder itself wrote, the one in the home folder, is read as well when there is one; it is only read, and
the test never shows a name from it.
"""
import copy
import os
import plistlib
import shutil
import struct
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsstore  # noqa: E402
import macalias  # noqa: E402
import pngio  # noqa: E402
import write_look  # noqa: E402


class Store(unittest.TestCase):
    def test_what_is_built_is_read_back_in_the_order_of_the_names(self):
        made = [
            ("b.txt", "Iloc", "blob", b"\x00" * 16),
            (".", "vSrn", "long", 1),
            ("A.app", "Iloc", "blob", b"\x01" * 16),
            (".", "bwsp", "blob", b"plist"),
        ]
        read = dsstore.read(dsstore.build(made))
        self.assertEqual([(r[0], r[1]) for r in read], [(".", "bwsp"), (".", "vSrn"), ("A.app", "Iloc"), ("b.txt", "Iloc")])
        self.assertEqual(sorted(read), sorted(made))

    def test_every_type_of_value_comes_back(self):
        made = [("x", "tsta", "bool", True), ("x", "tstb", "long", 7), ("x", "tstc", "blob", b"\x00\xff"), ("x", "tstd", "ustr", "caf\u00e9"),
                ("x", "tste", "type", "icnv"), ("x", "tstf", "comp", 2 ** 40 + 5), ("x", "tstg", "dutc", 9)]
        self.assertEqual(dsstore.read(dsstore.build(made)), made)

    def test_the_head_and_the_root_block_are_where_finder_looks(self):
        data = dsstore.build([(".", "vSrn", "long", 1)])
        self.assertEqual(data[:8], b"\x00\x00\x00\x01Bud1")
        offset, size, again = struct.unpack(">III", data[8:20])
        self.assertEqual(offset, again)
        self.assertEqual(len(data), offset + 4 + size, "the root block is the last block of the file, as Finder leaves it")
        table, toc, _lists = dsstore._blocks(data)
        self.assertEqual(toc, {"DSDB": 1})
        self.assertEqual(len(table), 3)

    def test_taken_and_free_blocks_tile_the_whole_space_once(self):
        data = dsstore.build([(".", "vSrn", "long", 1)])
        table, _toc, lists = dsstore._blocks(data)
        spans = [(0, 32)] + [(a & ~0x1F, 1 << (a & 0x1F)) for a in table]
        for width, offsets in enumerate(lists):
            spans += [(o, 1 << width) for o in offsets]
        spans.sort()
        cursor = 0
        for offset, size in spans:
            self.assertEqual(offset, cursor, "a gap or an overlap at %#x" % offset)
            self.assertEqual(offset % size, 0, "block %#x of %d is not aligned" % (offset, size))
            cursor = offset + size
        self.assertEqual(cursor, 1 << 31)

    def test_one_page_is_the_limit(self):
        many = [("item%03d" % i, "Iloc", "blob", b"\x00" * 16) for i in range(400)]
        with self.assertRaises(ValueError):
            dsstore.build(many)

    def test_a_file_that_is_not_a_store_is_refused(self):
        with self.assertRaises(ValueError):
            dsstore.read(b"not a store at all, but long enough to have a head of thirty-six bytes")

    @unittest.skipUnless(os.path.isfile(os.path.expanduser("~/.DS_Store")), "no .DS_Store of Finder's own in the home folder")
    def test_a_file_finder_wrote_is_read_and_its_records_are_written_back_byte_for_byte(self):
        with open(os.path.expanduser("~/.DS_Store"), "rb") as handle:
            data = handle.read()
        records = dsstore.read(data)
        self.assertGreater(len(records), 1)
        keys = [dsstore.sort_key(r) for r in records]
        self.assertEqual(keys, sorted(keys), "Finder's own order is the one this module sorts by")
        table, toc, lists = dsstore._blocks(data)
        taken = [(0, 32)] + [(a & ~0x1F, 1 << (a & 0x1F)) for a in table]
        self.assertEqual(dsstore.free_lists(taken), lists, "the free lists follow from the blocks in use")
        again = [dsstore.decode_record(dsstore.encode_record(*r), 0)[0] for r in records]
        self.assertEqual(again, records)


class Alias(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.mkdtemp(prefix="cursio-alias-test.")
        os.mkdir(os.path.join(self.root, ".background"))
        self.picture = os.path.join(self.root, ".background", "background.png")
        with open(self.picture, "wb") as handle:
            handle.write(b"png")

    def tearDown(self):
        shutil.rmtree(self.root)

    def test_the_record_is_whole_and_says_what_and_where_the_file_is(self):
        data = macalias.for_file(self.picture, self.root, "Cursio", "/Volumes/Cursio")
        self.assertEqual(len(data) % 2, 0)
        said = macalias.parse(data)
        stat = os.stat(self.picture)
        self.assertEqual((said["kind"], said["volume_name"], said["file_name"]), (0, "Cursio", "background.png"))
        self.assertEqual(said["cnid"], stat.st_ino)
        self.assertEqual(said["folder_cnid"], os.stat(os.path.dirname(self.picture)).st_ino)
        self.assertEqual(said["cnid_path"], [os.stat(os.path.dirname(self.picture)).st_ino, stat.st_ino])
        self.assertEqual((said["unicode_name"], said["posix_path"], said["mount_point"]), ("background.png", "/.background/background.png", "/Volumes/Cursio"))
        self.assertEqual(said["carbon_path"], "Cursio:.background:background.png")

    def test_a_cut_record_is_refused(self):
        data = macalias.for_file(self.picture, self.root, "Cursio", "/Volumes/Cursio")
        with self.assertRaises(ValueError):
            macalias.parse(data[:-3])

    def test_a_file_beside_the_volume_is_refused(self):
        with self.assertRaises(ValueError):
            macalias.for_file(os.path.join(self.root, "..", "elsewhere"), self.root, "Cursio", "/Volumes/Cursio")


class Look(unittest.TestCase):
    """write_look.py on a folder that is laid out as the image is."""

    def setUp(self):
        self.layout = write_look.load_layout()
        self.mount = tempfile.mkdtemp(prefix="cursio-look-test.")
        os.mkdir(os.path.join(self.mount, ".background"))
        for name in ("background.png", "background@2x.png"):
            shutil.copy(os.path.join(HERE, name), os.path.join(self.mount, ".background", name))
        os.mkdir(os.path.join(self.mount, "Cursio.app"))
        # The link that the image holds beside the app (a link to a folder that may not be on this machine is still a link).
        os.symlink("/Applications", os.path.join(self.mount, "Applications"))

    def tearDown(self):
        shutil.rmtree(self.mount)

    def write(self, layout=None):
        layout = layout or self.layout
        with open(os.path.join(self.mount, ".DS_Store"), "wb") as handle:
            handle.write(dsstore.build(write_look.records(layout, self.mount, "Cursio", None)))

    def test_what_is_written_checks_out(self):
        self.write()
        self.assertEqual(write_look.problems(self.layout, self.mount, "Cursio", None), [])

    def test_it_says_what_finder_will_read(self):
        self.write()
        with open(os.path.join(self.mount, ".DS_Store"), "rb") as handle:
            look = write_look.read_look(handle.read())
        window = self.layout["window"]
        self.assertEqual(look["window"], "{{%d, %d}, {%d, %d}}" % (window["x"], window["y"], window["width"], window["height"] + window["title_bar"]))
        # Mended: this pinned the old sizes (128 and 13); the store must say what the layout says, whatever that is.
        self.assertEqual((look["icon_size"], look["text_size"], look["background_type"]), (float(self.layout["icon_size"]), float(self.layout["text_size"]), 2))
        self.assertEqual(look["ground"], write_look.ground_of(self.layout))
        self.assertEqual(look["picture"]["path"], "/.background/background.png")
        self.assertEqual(look["items"], {name: {"x": at["x"], "y": at["y"]} for name, at in self.layout["items"].items()})

    def test_the_two_sized_picture_is_named_when_the_volume_has_it(self):
        with open(os.path.join(self.mount, ".background", "background.tiff"), "wb") as handle:
            handle.write(b"tiff")
        self.write()
        with open(os.path.join(self.mount, ".DS_Store"), "rb") as handle:
            self.assertEqual(write_look.read_look(handle.read())["picture"]["path"], "/.background/background.tiff")
        self.assertEqual(write_look.problems(self.layout, self.mount, "Cursio", None), [])

    def test_the_app_goes_by_the_name_it_has_in_the_image(self):
        os.rename(os.path.join(self.mount, "Cursio.app"), os.path.join(self.mount, "Cursio Trial.app"))
        with open(os.path.join(self.mount, ".DS_Store"), "wb") as handle:
            handle.write(dsstore.build(write_look.records(self.layout, self.mount, "Cursio", "Cursio Trial.app")))
        self.assertEqual(write_look.problems(self.layout, self.mount, "Cursio", "Cursio Trial.app"), [])
        self.assertTrue(write_look.problems(self.layout, self.mount, "Cursio", None), "under the layout's own name the app is missing")

    def test_no_store_is_a_problem(self):
        self.assertEqual(write_look.problems(self.layout, self.mount, "Cursio", None), ["there is no .DS_Store in the image"])

    def test_a_store_that_is_not_one_is_a_problem(self):
        with open(os.path.join(self.mount, ".DS_Store"), "wb") as handle:
            handle.write(b"x" * 100)
        self.assertIn("cannot be read", write_look.problems(self.layout, self.mount, "Cursio", None)[0])

    def test_each_way_the_look_can_be_wrong_is_found(self):
        self.write()
        cases = {}
        wider = copy.deepcopy(self.layout)
        wider["window"]["width"] += 20
        cases["the window is"] = (wider, "Cursio", None)
        moved = copy.deepcopy(self.layout)
        moved["items"]["Cursio.app"]["x"] += 10
        cases["Cursio.app stands at"] = (moved, "Cursio", None)
        paler = copy.deepcopy(self.layout)
        paler["ground"] = "f0f0f0" if self.layout["ground"] != "f0f0f0" else "e0e0e0"
        cases["the ground colour is"] = (paler, "Cursio", None)
        bigger = copy.deepcopy(self.layout)
        bigger["icon_size"] = 96
        cases["the icons are"] = (bigger, "Cursio", None)
        cases["the volume"] = (self.layout, "Other", None)
        for text, (layout, volume, app) in cases.items():
            found = write_look.problems(layout, self.mount, volume, app)
            self.assertTrue(any(text in line for line in found), "%r was not found in %r" % (text, found))

    def test_a_picture_that_was_replaced_after_the_store_was_written_is_found(self):
        # The alias holds the number the volume gave the file; a copy put in its place has another one, and Finder would not find it by that.
        self.write()
        picture = os.path.join(self.mount, ".background", "background.png")
        spare = os.path.join(self.mount, ".background", "spare")
        shutil.copy(picture, spare)
        os.replace(spare, picture)
        found = write_look.problems(self.layout, self.mount, "Cursio", None)
        self.assertTrue(any("number" in line for line in found), found)

    def test_a_picture_that_came_after_the_store_was_written_is_found(self):
        self.write()
        with open(os.path.join(self.mount, ".background", "background.tiff"), "wb") as handle:
            handle.write(b"tiff")
        found = write_look.problems(self.layout, self.mount, "Cursio", None)
        self.assertTrue(any("background.tiff" in line for line in found), found)

    def test_a_place_for_something_that_is_gone_is_found(self):
        # The layout has the app and the link, so the store is written with a place for one more file, which is then taken away.
        more = copy.deepcopy(self.layout)
        more["items"]["notes.txt"] = {"x": 100, "y": 100}
        with open(os.path.join(self.mount, "notes.txt"), "w") as handle:
            handle.write("x")
        self.write(more)
        os.remove(os.path.join(self.mount, "notes.txt"))
        found = write_look.problems(self.layout, self.mount, "Cursio", None)
        self.assertTrue(any("notes.txt" in line and "not in the image" in line for line in found), found)

    def test_something_else_in_the_image_is_found_visible_or_hidden(self):
        self.write()
        for name in ("notes.txt", ".secret"):
            with open(os.path.join(self.mount, name), "w") as handle:
                handle.write("x")
        found = write_look.problems(self.layout, self.mount, "Cursio", None)
        self.assertTrue(any("notes.txt is in the image" in line for line in found), found)
        self.assertTrue(any(".secret is in the image" in line for line in found), found)

    def test_the_image_that_is_made_may_hold_another_file_and_the_one_that_is_released_may_not(self):
        self.write()
        with open(os.path.join(self.mount, "notes.txt"), "w") as handle:
            handle.write("x")
        with open(os.path.join(self.mount, ".background", "extra.png"), "wb") as handle:
            handle.write(b"x")
        self.assertEqual(write_look.problems(self.layout, self.mount, "Cursio", None, lenient=True), [])
        self.assertEqual(len(write_look.problems(self.layout, self.mount, "Cursio", None)), 2)

    def test_what_a_volume_leaves_of_its_own_is_let_pass(self):
        self.write()
        os.mkdir(os.path.join(self.mount, ".fseventsd"))
        os.mkdir(os.path.join(self.mount, ".Trashes"))
        with open(os.path.join(self.mount, ".VolumeIcon.icns"), "wb") as handle:
            handle.write(b"icns")
        self.assertEqual(write_look.problems(self.layout, self.mount, "Cursio", None), [])

    def test_the_pictures_files_are_looked_at(self):
        self.write()
        folder = os.path.join(self.mount, ".background")
        pngio.write(os.path.join(folder, "background@2x.png"), 10, 10, [bytes(30)] * 10, 3, 144)
        with open(os.path.join(folder, "extra.png"), "wb") as handle:
            handle.write(b"x")
        found = write_look.problems(self.layout, self.mount, "Cursio", None)
        window = self.layout["window"]
        self.assertTrue(any("background@2x.png is 10 x 10 and the window needs %d x %d" % (2 * window["width"], 2 * window["height"]) in line for line in found), found)
        self.assertTrue(any("extra.png is not one of the picture's files" in line for line in found), found)
        with open(os.path.join(folder, "background.png"), "wb") as handle:
            handle.write(b"not a png")
        self.assertTrue(any("background.png is not a PNG" in line for line in write_look.problems(self.layout, self.mount, "Cursio", None)))

    def test_the_one_sized_picture_is_needed_even_when_the_two_sized_one_is_named(self):
        with open(os.path.join(self.mount, ".background", "background.tiff"), "wb") as handle:
            handle.write(b"tiff")
        self.write()
        os.remove(os.path.join(self.mount, ".background", "background.png"))
        found = write_look.problems(self.layout, self.mount, "Cursio", None)
        self.assertTrue(any("the image has no .background/background.png" in line for line in found), found)

    def test_a_missing_app_is_found(self):
        self.write()
        os.rmdir(os.path.join(self.mount, "Cursio.app"))
        found = write_look.problems(self.layout, self.mount, "Cursio", None)
        self.assertTrue(any("Cursio.app is not in the image" in line for line in found), found)

    def test_a_missing_link_is_found(self):
        # The place for the app to be dragged onto is in the layout, so an image that has the app and no link is wrong.
        self.write()
        os.remove(os.path.join(self.mount, "Applications"))
        found = write_look.problems(self.layout, self.mount, "Cursio", None)
        self.assertTrue(any("Applications is not in the image" in line for line in found), found)

    def test_the_layout_has_the_app_and_the_link_and_the_store_places_both(self):
        self.assertEqual(sorted(self.layout["items"]), ["Applications", "Cursio.app"])
        self.write()
        with open(os.path.join(self.mount, ".DS_Store"), "rb") as handle:
            places = write_look.read_look(handle.read())["items"]
        self.assertEqual(sorted(places), ["Applications", "Cursio.app"])
        for name, at in self.layout["items"].items():
            self.assertEqual(places[name], {"x": at["x"], "y": at["y"]}, name)

    def test_another_link_than_applications_is_found(self):
        self.write()
        os.symlink("Cursio.app", os.path.join(self.mount, "Cursio alias"))
        found = write_look.problems(self.layout, self.mount, "Cursio", None)
        self.assertTrue(any("Cursio alias is in the image and the layout has no place for it" in line for line in found), found)
        self.assertEqual(write_look.problems(self.layout, self.mount, "Cursio", None, lenient=True), [])

    def put_a_mark_on(self, name, scale, at):
        """Writes the picture `name` of the volume again with a dark mark of 6 x 6 points at `at` (points), as a word would be."""
        path = os.path.join(self.mount, ".background", name)
        width, height, rgba = pngio.read(path)
        rows = [bytearray(rgba[4 * y * width:4 * (y + 1) * width]) for y in range(height)]
        for y in range(int(at[1] * scale), int((at[1] + 6) * scale)):
            for x in range(int(at[0] * scale), int((at[0] + 6) * scale)):
                rows[y][4 * x:4 * x + 3] = bytes((20, 20, 20))
        pngio.write(path, width, height, [bytes(b for i, b in enumerate(row) if i % 4 != 3) for row in rows], 3, 72 * scale)

    def test_a_word_on_the_picture_is_found(self):
        # The picture holds no word: a mark anywhere outside the arrow's box, in either file, is named, in a made image and in a released one.
        self.write()
        self.assertEqual(write_look.problems(self.layout, self.mount, "Cursio", None), [])
        self.put_a_mark_on("background.png", 1, (300, 330))
        self.put_a_mark_on("background@2x.png", 2, (40, 30))
        for lenient in (False, True):
            found = write_look.problems(self.layout, self.mount, "Cursio", None, lenient=lenient)
            self.assertTrue(any("background.png has something on it that is neither the ground nor the arrow, at (300, 330) points" in line for line in found), found)
            self.assertTrue(any("background@2x.png has something on it that is neither the ground nor the arrow, at (40, 30) points" in line for line in found), found)
            self.assertTrue(all("the picture holds no word" in line for line in found if "has something on it" in line), found)


if __name__ == "__main__":
    unittest.main(verbosity=2)
