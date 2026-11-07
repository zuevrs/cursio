#!/usr/bin/env python3
"""The cases of release/gen_notices.py for a crate that ships no licence file.

A small fake workspace is made in a temporary folder: a root crate called `cursio` that depends, by path, on one crate for each case
(no network, no registry), and the generator is run on it as a person runs it.

    python3 release/gen_notices_test.py
"""
import importlib.util
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("gen_notices", HERE / "gen_notices.py")
gen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gen)

HEADING = "The crate ships no licence file. This is the standard text of the licence it names, with the authors its Cargo.toml names."
# name -> (license, authors, a licence file to put in its folder or None)
CRATES = {
    "mit-comma": ("MIT", ["Doe, Jane <jane@example.org>", "Rae Smith <rae@example.org>"], None),
    "mit-one": ("MIT", ["Ada Lovelace <ada@example.org>"], None),
    "mit-email-only": ("MIT", ["<nobody@example.org>"], None),
    "mit-bare-address": ("MIT", ["bare@example.org", "Cy Dee cy@example.org"], None),
    "apache-none": ("Apache-2.0", [], None),
    "order-zlib-apache-mit": ("Zlib OR Apache-2.0 OR MIT", ["A B"], None),
    "order-isc-zlib": ("ISC OR Zlib", ["A B"], None),
    "order-apache-bsd3": ("Apache-2.0 OR BSD-3-Clause", ["A B"], None),
    "order-bsd2-bsd3": ("BSD-2-Clause OR BSD-3-Clause", ["A B"], None),
    "old-slash": ("MIT/Apache-2.0", ["A B"], None),
    "unlicense": ("Unlicense", ["A B"], None),
    "cczero": ("CC0-1.0", ["A B"], None),
    "boost": ("BSL-1.0", ["A B"], None),
    "bsd2": ("BSD-2-Clause", ["A B"], None),
    "zlib": ("Zlib", ["A B"], None),
    "mpl": ("MPL-2.0", ["A B"], None),
    "and-expr": ("MIT AND Unicode-3.0", ["A B"], None),
    "with-expr": ("Apache-2.0 WITH LLVM-exception", ["A B"], None),
    "has-file": ("MIT", ["A B"], "LICENSE-MIT"),
}


def toml_list(items):
    return "[" + ", ".join('"' + i.replace('"', '\\"') + '"' for i in items) + "]"


class Notices(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory(prefix="gen-notices-")
        root = Path(cls.tmp.name)
        deps = ""
        for name, (licence, authors, file) in CRATES.items():
            d = root / "crates" / name
            (d / "src").mkdir(parents=True)
            (d / "src" / "lib.rs").write_text("")
            (d / "Cargo.toml").write_text(
                f'[package]\nname = "{name}"\nversion = "1.2.3"\nedition = "2021"\nlicense = "{licence}"\n'
                f"authors = {toml_list(authors)}\n")
            if file:
                (d / file).write_text("THE LICENCE FILE OF THE CRATE ITSELF\n")
            deps += f'{name} = {{ path = "crates/{name}" }}\n'
        (root / "src").mkdir()
        (root / "src" / "lib.rs").write_text("")
        # The icons of the interface, as the real folder has them, so that the whole file can be read for their notice (b898).
        (root / "assets" / "icons").mkdir(parents=True)
        for name in ("LICENSE", "SOURCES.tsv"):
            (root / "assets" / "icons" / name).write_text((gen.ROOT / "assets" / "icons" / name).read_text())
        (root / "Cargo.toml").write_text(f'[package]\nname = "cursio"\nversion = "0.0.0"\nedition = "2021"\n\n[dependencies]\n{deps}')
        subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=root, check=True, capture_output=True)
        out = root / "licences.txt"
        r = subprocess.run([sys.executable, str(HERE / "gen_notices.py"), "--root", str(root), "--out", str(out)],
                           capture_output=True, text=True)
        assert r.returncode == 0, r.stderr
        cls.said = r.stdout
        cls.text = out.read_text()
        cls.sections = {}
        parts = cls.text.split(gen.RULE + "\n")
        for part in parts:
            first = part.split(" 1.2.3", 1)[0]
            if first in CRATES:
                cls.sections[first] = part

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def test_every_standard_licence_has_its_text(self):
        for name in gen.STANDARD:
            self.assertGreater(len((gen.TEXTS / f"{name}.txt").read_text().strip()), 300, name)

    def test_the_heading_says_it_in_plain_words(self):
        for name in ("mit-one", "apache-none", "unlicense", "boost"):
            self.assertIn(HEADING, self.sections[name], name)

    def test_the_authors_are_the_copyright_line_and_the_address_is_dropped(self):
        s = self.sections["mit-one"]
        self.assertIn("\nCopyright (c) Ada Lovelace\n", s)
        # CHANGED by fix108 `o7` (L8 of fix103): this test kept the address on purpose ("the line of the package header still names the
        # address as the package wrote it; the copyright line does not"). The header line drops it too now, as the copyright line does.
        self.assertIn("\nauthors named in the package: Ada Lovelace\n", s)
        self.assertNotIn("Copyright (c) Ada Lovelace <", s)
        self.assertNotIn("ada@example.org", s)

    def test_no_address_of_an_author_is_anywhere_in_the_text(self):
        # An address that a person put in a Cargo.toml is theirs: it is not copied into the file that every download carries.
        self.assertNotIn("example.org", self.text)
        self.assertNotIn("@", "".join(line for line in self.text.splitlines(keepends=True) if "authors named in the package" in line))
        self.assertIn("\nauthors named in the package: Doe, Jane; Rae Smith\n", self.sections["mit-comma"])
        # A package whose authors are only addresses has no names to give, and says nothing of authors.
        self.assertNotIn("authors named in the package", self.sections["mit-email-only"])
        # An address with no angle brackets round it is an address all the same.
        s = self.sections["mit-bare-address"]
        self.assertIn("\nauthors named in the package: Cy Dee\n", s)
        self.assertIn("\nCopyright (c) Cy Dee\n", s)

    def test_a_name_with_a_comma_stays_whole(self):
        s = self.sections["mit-comma"]
        self.assertIn("\nCopyright (c) Doe, Jane; Rae Smith\n", s)
        self.assertNotIn("Copyright (c) Doe, Jane; Rae Smith <", s)
        self.assertNotIn("jane@example.org\n\nThe MIT", s)

    def test_an_author_that_is_only_an_address_is_not_a_name(self):
        s = self.sections["mit-email-only"]
        self.assertIn("\nCopyright (c) The authors of the crate mit-email-only\n", s)
        self.assertNotIn("Copyright (c) <", s)

    def test_no_authors_invents_no_name(self):
        s = self.sections["apache-none"]
        self.assertIn("\nCopyright (c) The authors of the crate apache-none\n", s)
        self.assertIn("Apache License", s)
        self.assertIn("TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION", s)

    def test_an_or_expression_takes_the_first_in_the_order(self):
        self.assertIn("--- MIT (standard text)", self.sections["order-zlib-apache-mit"])
        self.assertIn("--- ISC (standard text)", self.sections["order-isc-zlib"])
        self.assertIn("--- Apache-2.0 (standard text)", self.sections["order-apache-bsd3"])
        self.assertIn("--- BSD-3-Clause (standard text)", self.sections["order-bsd2-bsd3"])
        self.assertIn("--- MIT (standard text)", self.sections["old-slash"])

    def test_the_single_licences_have_their_own_text(self):
        self.assertIn("Neither the name of", self.sections["order-bsd2-bsd3"])
        self.assertIn("Boost Software License", self.sections["boost"])
        self.assertIn("1. The origin of this software must not be misrepresented", self.sections["zlib"])
        self.assertIn("Redistributions in binary form must reproduce", self.sections["bsd2"])
        self.assertNotIn("Neither the name of", self.sections["bsd2"])

    def test_a_dedication_to_the_public_domain_has_no_copyright_line(self):
        for name in ("unlicense", "cczero"):
            self.assertIn("--- ", self.sections[name])
            self.assertNotIn("Copyright (c)", self.sections[name], name)
        self.assertIn("free and unencumbered software", self.sections["unlicense"])
        self.assertIn("CC0 1.0 Universal", self.sections["cczero"])

    def test_a_licence_with_no_fixed_text_keeps_its_line_and_is_listed_for_a_person(self):
        for name in ("mpl", "and-expr", "with-expr"):
            s = self.sections[name]
            self.assertIn("(this package carries no licence file; the licence is the one named above)", s, name)
            self.assertNotIn("standard text", s, name)
        tail = self.text.split("whose licence has no standard text here:\n", 1)[1]
        self.assertIn("  mpl 1.2.3 (MPL-2.0)", tail)
        self.assertIn("  and-expr 1.2.3 (MIT AND Unicode-3.0)", tail)
        self.assertIn("  with-expr 1.2.3 (Apache-2.0 WITH LLVM-exception)", tail)
        self.assertNotIn("mit-one", tail)

    def test_a_crate_with_its_own_file_keeps_it_and_gets_no_standard_text(self):
        s = self.sections["has-file"]
        self.assertIn("THE LICENCE FILE OF THE CRATE ITSELF", s)
        self.assertNotIn("standard text", s)
        self.assertNotIn("has-file", self.text.split("(above):\n", 1)[1])

    def test_the_summary_counts_the_two_kinds(self):
        given = len(CRATES) - 3 - 1  # all but the three with no fixed text and the one with a file
        self.assertIn(f"{given} crates whose package has no licence file, with the standard text of the licence they name (above):", self.text)
        self.assertIn("3 crates whose package has no licence file and whose licence has no standard text here:", self.text)
        self.assertIn(f"{given} without a licence file given the standard text, 3 without one and left for a person", self.said)

    def test_the_choice_and_the_line_as_plain_functions(self):
        self.assertEqual(gen.standard_licence("MIT OR Apache-2.0"), "MIT")
        self.assertEqual(gen.standard_licence("Apache-2.0/MIT"), "MIT")
        self.assertEqual(gen.standard_licence("mit or zlib"), "MIT")
        self.assertIsNone(gen.standard_licence("(MIT OR Apache-2.0) AND Unicode-3.0"))
        self.assertIsNone(gen.standard_licence("GPL-3.0-only"))
        self.assertIsNone(gen.standard_licence(None))
        self.assertEqual(gen.copyright_line({"name": "x", "authors": ["A <a@b.c>", "B"]}), "Copyright (c) A, B")
        self.assertEqual(gen.copyright_line({"name": "x", "authors": None}), "Copyright (c) The authors of the crate x")

    def test_the_font_that_is_in_the_app_has_its_notice_and_its_licence_in_the_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.assertEqual(gen.fonts(root), [], "no folder, no section")
            (root / "assets" / "fonts").mkdir(parents=True)
            self.assertEqual(gen.fonts(root), [], "a folder with nothing in it, no section")
            (root / "assets" / "fonts" / "NOTICE").write_text("THE NOTICE OF THE FONT\n")
            (root / "assets" / "fonts" / "LICENSE").write_text("THE MIT TEXT\n")
            lines = gen.fonts(root)
            text = "\n".join(lines)
            self.assertIn("--- assets/fonts/NOTICE\nTHE NOTICE OF THE FONT", text)
            self.assertIn("--- assets/fonts/LICENSE\nTHE MIT TEXT", text)
            self.assertLess(text.index("THE NOTICE OF THE FONT"), text.index("THE MIT TEXT"))
            self.assertEqual(lines[0], gen.RULE)

    def test_the_icons_of_the_interface_have_their_licence_and_their_sources_in_the_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.assertEqual(gen.icons(root), [], "no folder, no section")
            (root / "assets" / "icons").mkdir(parents=True)
            self.assertEqual(gen.icons(root), [], "a folder with nothing in it, no section")
            (root / "assets" / "icons" / "LICENSE").write_text("THE MIT TEXT OF THE SET\n")
            (root / "assets" / "icons" / "SOURCES.tsv").write_text("file\torigin\thugeicons\nalert.svg\tfree\talert-02.svg\nblank.svg\thand\t-\n")
            lines = gen.icons(root)
            text = "\n".join(lines)
            self.assertEqual(lines[0], gen.RULE)
            self.assertIn("--- assets/icons/LICENSE\nTHE MIT TEXT OF THE SET\n", text)
            self.assertIn("--- assets/icons/SOURCES.tsv\nfile\torigin\thugeicons\nalert.svg\tfree\talert-02.svg\nblank.svg\thand\t-\n", text)
            # The licence first, then who it is for, and the words that say what each origin of the table means between them.
            self.assertLess(text.index("THE MIT TEXT OF THE SET"), text.index("`hand`"))
            self.assertLess(text.index("`hand`"), text.index("alert.svg\tfree"))
            (root / "assets" / "icons" / "SOURCES.tsv").unlink()
            self.assertNotIn("SOURCES.tsv", "\n".join(gen.icons(root)), "the licence alone is still a section, with no word about a table that is not there")
            self.assertIn("THE MIT TEXT OF THE SET", "\n".join(gen.icons(root)))

    def test_the_real_icons_licence_and_sources_are_in_the_file_whole_and_name_hugeicons(self):
        text = "\n".join(gen.icons(gen.ROOT))
        folder = gen.ROOT / "assets" / "icons"
        self.assertIn("Hugeicons", text.splitlines()[1], "the heading says whose set it is")
        self.assertIn((folder / "LICENSE").read_text().strip(), text)
        self.assertIn("Copyright (c) Hugeicons", text)
        self.assertIn("Permission is hereby granted, free of charge", text)
        self.assertIn((folder / "SOURCES.tsv").read_text().strip(), text)

    def test_the_file_that_a_person_downloads_carries_the_notice_of_the_icons(self):
        # b898: r186 put the Hugeicons set in the app, and the file that the release ships had the logos and the font and not the icons.
        self.assertIn("--- assets/icons/LICENSE\nMIT License\n\nCopyright (c) Hugeicons\n", self.text)
        self.assertIn("alert.svg\tfree\talert-02.svg", self.text)
        self.assertIn("and the icons, the logos and the font at the end", self.text)
        # Before the summaries that close the file, as the notices of the logos and of the font are.
        self.assertLess(self.text.index("--- assets/icons/LICENSE"), self.text.index("whose package has no licence file"))

    def test_the_texts_of_the_icon_set_licences_are_read_from_notices_md_whole(self):
        page = "\n".join([
            "# Notices", "", "## Names", "", "A section before.", "```text", "NOT A LICENCE BEFORE", "```", "",
            "## The licence texts of the icon sets in the font", "", "A paragraph that is no licence.", "",
            "### First Licence, Version 1", "", "```text", "FIRST LINE", "", "  an indented line", "```", "",
            "### A heading with no text", "", "words only", "",
            "### Second Licence", "", "```text", "SECOND LINE", "```", "",
            "## A section after", "", "```text", "NOT A LICENCE AFTER", "```", ""])
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.assertEqual(gen.icon_set_licences(root), [], "no NOTICES.md, no texts")
            (root / "NOTICES.md").write_text("# Notices\n\n## Names\n\nwords\n")
            self.assertEqual(gen.icon_set_licences(root), [], "no section, no texts")
            (root / "NOTICES.md").write_text(page + "\n")
            self.assertEqual(
                gen.icon_set_licences(root),
                ["--- First Licence, Version 1", "FIRST LINE", "", "  an indented line", "", "--- Second Licence", "SECOND LINE", ""])
            self.assertEqual(gen.fonts(root), [], "texts alone are no font: with no folder of the font there is no section")
            (root / "assets" / "fonts").mkdir(parents=True)
            (root / "assets" / "fonts" / "NOTICE").write_text("THE NOTICE OF THE FONT\n")
            text = "\n".join(gen.fonts(root))
        self.assertLess(text.index("THE NOTICE OF THE FONT"), text.index("--- First Licence, Version 1"))
        self.assertLess(text.index("--- First Licence, Version 1"), text.index("--- Second Licence"))
        for gone in ("NOT A LICENCE", "A paragraph that is no licence", "A heading with no text", "```"):
            self.assertNotIn(gone, text)

    def test_the_real_notices_md_gives_the_three_licence_texts_the_font_asks_for(self):
        text = "\n".join(gen.icon_set_licences(gen.ROOT))
        for heading, first, last in [
            ("SIL Open Font License, Version 1.1", "SIL OPEN FONT LICENSE Version 1.1", "OTHER DEALINGS IN THE FONT SOFTWARE."),
            ("Apache License, Version 2.0", "Apache License", "limitations under the License."),
            ("Creative Commons Attribution 4.0 International", "Attribution 4.0 International",
             "Creative Commons may be contacted at creativecommons.org."),
        ]:
            with self.subTest(heading):
                self.assertIn(f"--- {heading}\n", text)
                body = text.split(f"--- {heading}\n", 1)[1]
                self.assertIn(first, body)
                self.assertIn(last, body)
        # The font's own notice names these three besides MIT; a licence it names that is not here would travel without its text.
        notice = (gen.ROOT / "assets" / "fonts" / "NOTICE").read_text()
        for said in ("SIL Open Font License 1.1", "Apache License 2.0", "Creative Commons Attribution 4.0"):
            self.assertIn(said, notice)

    def test_the_real_notices_md_names_enkia_as_the_origin_of_the_colours_of_tokyo_night_day_and_keeps_folkes_repository_as_the_one_the_numbers_were_read_from(self):
        # b999: the licence file of folke/tokyonight.nvim is the plain Apache-2.0 text with its copyright line left as the boilerplate, so it names no
        # holder; the colours are Tokyo Night's, by enkia (tokyo-night/tokyo-night-vscode-theme, MIT, "Copyright (c) 2018-present Enkia"). The line named
        # him in four words and gave neither his repository nor his licence's copyright line, which is what an MIT licence asks to be carried.
        lines = [line for line in (gen.ROOT / "NOTICES.md").read_text().splitlines() if line.startswith("- Tokyo Night Day:")]
        self.assertEqual(len(lines), 1, "one line for the look")
        line = lines[0]
        self.assertIn("https://github.com/tokyo-night/tokyo-night-vscode-theme", line, "enkia's repository is linked")
        self.assertIn("enkia", line, "and he is named")
        self.assertIn("MIT licence", line, "with his licence")
        self.assertIn("Copyright (c) 2018-present Enkia", line, "and its copyright line")
        self.assertIn("https://github.com/folke/tokyonight.nvim", line, "folke's repository stays, as the one that the numbers were read from")
        self.assertIn("Apache License 2.0", line, "with his licence")
        self.assertLess(line.index("tokyo-night-vscode-theme"), line.index("tokyonight.nvim"), "the origin of the colours comes before where the numbers were read")


if __name__ == "__main__":
    unittest.main(verbosity=1)
