#!/usr/bin/env python3
"""Cases for scan_scripts.py, on made-up scripts: `python3 release/windows/test_scan_scripts.py` (stdlib only, runs nothing it reads)."""
import importlib.util
import os
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True  # before the import below, so that no __pycache__ is left in the repository
HERE = os.path.dirname(os.path.abspath(__file__))
SPEC = importlib.util.spec_from_file_location("scan_scripts", os.path.join(HERE, "scan_scripts.py"))
scan_scripts = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(scan_scripts)


class Scan(unittest.TestCase):
    def verdict_of(self, text):
        with tempfile.NamedTemporaryFile("w", suffix=".sh", delete=False, newline="\n") as handle:
            handle.write(text)
        try:
            matches = scan_scripts.scan(handle.name)
            return scan_scripts.verdict(matches), [match[1] for match in matches]
        finally:
            os.unlink(handle.name)

    def test_a_script_with_nothing_of_a_unix_is_as_is(self):
        self.assertEqual(self.verdict_of("#!/bin/sh\nset -e\necho hello\nls -la\n"), ("as is", []))

    def test_a_path_in_tmp_is_a_line_to_edit(self):
        verdict, labels = self.verdict_of("printf 'dump /tmp/s.txt\\nquit\\n' > run.script\n")
        self.assertEqual(verdict, "edit")
        self.assertIn("/tmp in a file of steps or an argument of the app", labels)

    def test_a_program_of_the_mac_is_a_no(self):
        self.assertEqual(self.verdict_of("osascript -e 'tell app \"Finder\" to quit'\n")[0], "no")
        self.assertEqual(self.verdict_of("x=$(sips -g pixelWidth a.png)\n")[0], "no")

    def test_a_comment_says_nothing(self):
        self.assertEqual(self.verdict_of("# osascript and kill -9 and /Users/me are said here\necho ok # open /Applications/x\n"), ("as is", []))

    def test_a_word_in_a_quoted_text_that_has_a_hash_is_still_read(self):
        verdict, _ = self.verdict_of("echo 'a # b'; kill -9 $pid\n")
        self.assertEqual(verdict, "no")

    def test_a_signal_is_a_no_and_a_test_of_life_is_not(self):
        self.assertEqual(self.verdict_of("kill -9 $pid\n")[0], "no")
        self.assertEqual(self.verdict_of("trap 'cleanup' INT TERM\n")[0], "no")
        self.assertEqual(self.verdict_of("kill -0 $pid && echo up\n"), ("as is", []))

    def test_what_is_typed_into_a_pane_is_a_no_when_it_is_sh(self):
        self.assertEqual(self.verdict_of("printf 'type ls -la\\\\n' >> run.script\n")[0], "no")
        self.assertEqual(self.verdict_of("printf 'type echo hello\\\\n' >> run.script\n"), ("as is", []))

    def test_a_place_of_a_mac_is_a_no(self):
        self.assertEqual(self.verdict_of("cp /Applications/Cursio.app/x .\n")[0], "no")
        self.assertEqual(self.verdict_of("ls /Users/me/.claude\n")[0], "no")

    def test_a_bsd_option_is_an_edit(self):
        self.assertEqual(self.verdict_of("sed -i '' 's/a/b/' f\n")[0], "edit")
        self.assertEqual(self.verdict_of("n=$(stat -f %z f)\n")[0], "edit")

    def test_an_agent_by_its_name_is_an_edit(self):
        verdict, labels = self.verdict_of("claude --version\n")
        self.assertEqual(verdict, "edit")
        self.assertTrue(labels[0].startswith("an agent by its name"))

    def test_the_table_has_a_row_for_each_script_and_the_lines_have_a_place(self):
        with tempfile.TemporaryDirectory() as folder:
            first, second = os.path.join(folder, "a.sh"), os.path.join(folder, "b.sh")
            with open(first, "w", newline="\n") as handle:
                handle.write("echo ok\n")
            with open(second, "w", newline="\n") as handle:
                handle.write("echo ok\nln -s a b\n")
            rows = scan_scripts.table([first, second]).split("\n")
            self.assertEqual(len(rows), 4)
            self.assertIn("| `a.sh` | as is | nothing found |", rows[2])
            self.assertTrue(rows[3].startswith("| `b.sh` | no |"))
            self.assertEqual(scan_scripts.lines([second]), f"{second}:2: [no] ln -s (a symbolic link) (1x): ln -s a b")

    def test_a_file_that_is_not_there_is_a_mistake(self):
        self.assertEqual(scan_scripts.main(["no-such-file.sh"]), 2)
        self.assertEqual(scan_scripts.main([]), 2)


if __name__ == "__main__":
    sys.dont_write_bytecode = True
    unittest.main()
