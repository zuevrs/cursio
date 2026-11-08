#!/usr/bin/env python3
"""Tests of mark_unix_tests.py. Run: python3 release/windows/test_mark_unix_tests.py (standard library only)."""

import contextlib
import importlib.util
import io
import os
import shutil
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True  # no __pycache__ beside the script
HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("mark_unix_tests", os.path.join(HERE, "mark_unix_tests.py"))
mut = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mut)

SAMPLE = '''pub fn product() -> u32 {
    1
}

#[cfg(test)]
mod tests {
    use crate::os_socket::Stream as UnixStream;
    use std::process::Command;

    fn plain_helper() -> u32 {
        1
    }

    /// A stand-in agent: a script that a shell runs.
    fn stand_in() -> String {
        "#!/bin/sh\\nexit 0\\n".to_string()
    }

    #[cfg(unix)]
    fn gated_helper() {}

    #[cfg(unix)]
    fn twin() {}

    #[cfg(not(unix))]
    fn twin() {}

    #[test]
    fn plain() {
        assert_eq!(plain_helper(), 1);
    }

    #[test]
    fn runs_sh_c() {
        let _ = Command::new("sh").args(["-c", "exit 0"]).status();
    }

    #[test]
    fn makes_a_link() {
        let _ = std::fs::soft_link("a", "b");
        std::os::unix::fs::symlink("a", "b").unwrap();
    }

    #[test]
    fn calls_the_script_helper() {
        let text = stand_in();
        assert!(text.starts_with("#!"));
    }

    #[test]
    fn calls_a_gated_helper() {
        gated_helper();
    }

    #[test]
    fn calls_the_twin() {
        twin();
    }

    #[test]
    fn uses_libc() {
        let _ = unsafe { libc::kill(1, 0) };
    }

    #[test]
    #[cfg(unix)]
    fn already_gated() {
        let _ = Command::new("sh").args(["-c", "exit 0"]).status();
    }

    #[test]
    fn has_a_windows_branch() {
        if cfg!(windows) {
            return;
        }
        let _ = Command::new("sh").args(["-c", "exit 0"]).status();
    }

    #[test]
    fn names_a_path_as_data() {
        assert_eq!(std::path::Path::new("/bin/zsh").file_name().unwrap(), "zsh");
    }

    #[test]
    fn a_socket_that_windows_has() {
        let _: Option<UnixStream> = None;
    }

    #[test]
    #[cfg_attr(windows, ignore = "a reason")]
    fn already_ignored() {
        let _ = Command::new("sh").args(["-c", "exit 0"]).status();
    }

    // sh -c in a comment, and "sh -c" nowhere else
    #[test]
    fn mentions_it_in_a_comment() {}
}
'''

MAIN = "mod os_socket {\n    pub struct Stream;\n}\nmod sample;\nfn main() {}\n"


def make_crate(files, eol="\n"):
    root = tempfile.mkdtemp(prefix="mut_")
    os.makedirs(os.path.join(root, "src"))
    for rel, text in files.items():
        os.makedirs(os.path.dirname(os.path.join(root, rel)), exist_ok=True)
        with open(os.path.join(root, rel), "wb") as handle:
            handle.write(text.replace("\n", eol).encode("utf-8"))
    return root


def run(root, *args):
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        code = mut.main(["--root", root, *args])
    return code, out.getvalue()


def read(root, rel="src/sample.rs"):
    with open(os.path.join(root, rel), "rb") as handle:
        return handle.read().decode("utf-8")


def marked_names(output):
    names = []
    for line in output.splitlines():
        parts = line.split()
        if len(parts) > 2 and parts[1] == "fn" and "->" in line:
            names.append(parts[2])
    return names


LIBC_SAMPLE = '''#[cfg(test)]
mod tests {
    fn at_exit() {
        unsafe { libc::atexit(done) };
    }

    #[test]
    fn a_pid_and_an_exit_hook_are_on_windows_too() {
        let _ = unsafe { libc::getpid() };
        at_exit();
    }

    #[test]
    fn an_errno_is_a_number_that_means_something_else_on_windows() {
        let _ = std::io::Error::from_raw_os_error(libc::EACCES);
    }

    #[test]
    fn a_call_that_only_a_unix_has() {
        let _ = unsafe { libc::geteuid() };
    }
}

struct Pipe;
impl std::io::Write for Pipe {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::from_raw_os_error(unsafe { libc::geteuid() } as i32))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
'''


class Libc(unittest.TestCase):
    def test_a_name_that_the_libc_crate_has_for_windows_is_no_ask_of_a_unix_and_an_errno_and_a_unix_call_are(self):
        root = make_crate({"src/main.rs": "mod sample;\nfn main() {}\n", "src/sample.rs": LIBC_SAMPLE})
        self.addCleanup(shutil.rmtree, root, True)
        _, out = run(root)
        self.assertEqual(
            sorted(marked_names(out)),
            ["a_call_that_only_a_unix_has", "an_errno_is_a_number_that_means_something_else_on_windows"],
            out,
        )
        self.assertIn("a Unix errno number", out)

    def test_a_method_of_a_trait_impl_is_told_and_not_taken_away_alone(self):
        sample = "#[cfg(test)]\nmod more {\n    struct Pipe;\n    impl std::io::Write for Pipe {\n        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {\n            Ok(unsafe { libc::geteuid() } as usize)\n        }\n        fn flush(&mut self) -> std::io::Result<()> {\n            Ok(())\n        }\n    }\n}\n"
        root = make_crate({"src/main.rs": "mod sample;\nfn main() {}\n", "src/sample.rs": sample})
        self.addCleanup(shutil.rmtree, root, True)
        _, out = run(root)
        self.assertEqual(marked_names(out), [], out)
        self.assertIn("gate the whole impl by hand", out)


class Lexer(unittest.TestCase):
    def test_the_insides_of_comments_strings_and_characters_are_blanked_and_a_lifetime_is_not_a_character(self):
        src = 'fn f<\'a>(x: &\'a str) { let c = \'{\'; let s = "}"; let r = r#"} "q" {"#; /* { */ // }\n let u = \'\\u{7d}\'; }\n'
        code, text = mut.mask(src)
        closes = mut.brace_map(code)
        self.assertEqual(len(closes), 1, code)
        self.assertEqual(len(code), len(src))
        self.assertEqual(code.count("\n"), src.count("\n"))
        self.assertIn('"}"', text)  # `text` keeps the strings and blanks only the comments
        self.assertNotIn("// }", text)


class Cfg(unittest.TestCase):
    def test_what_stands_for_a_unix_and_what_for_a_windows(self):
        table = [
            ("unix", True, False),
            ("not(windows)", True, False),
            ("all(unix, test)", True, False),
            ("target_os = \"macos\"", True, False),
            ("target_family = \"unix\"", True, False),
            ("any(unix, windows)", False, False),
            ("windows", False, True),
            ("not(unix)", False, True),
            ("test", False, False),
            ("any(target_os = \"linux\", target_os = \"macos\")", True, False),
        ]
        for text, unix, windows in table:
            p = mut.parse_cfg(text)
            self.assertEqual(mut.unix_only(p), unix, text)
            self.assertEqual(mut.windows_only(p), windows, text)


class Marks(unittest.TestCase):
    def setUp(self):
        self.root = make_crate({"src/main.rs": MAIN, "src/sample.rs": SAMPLE})
        self.addCleanup(shutil.rmtree, self.root, True)

    def test_a_dry_run_says_what_it_would_mark_and_writes_nothing(self):
        before = read(self.root)
        code, out = run(self.root)
        self.assertEqual(code, 0)
        self.assertEqual(read(self.root), before)
        self.assertIn("a dry run", out)
        self.assertEqual(
            sorted(marked_names(out)),
            sorted(["runs_sh_c", "makes_a_link", "calls_the_script_helper", "calls_a_gated_helper", "uses_libc"]),
            out,
        )

    def test_a_helper_with_a_twin_a_path_as_data_a_socket_of_the_crate_and_a_windows_branch_are_left_alone(self):
        _, out = run(self.root)
        for name in ("plain", "calls_the_twin", "names_a_path_as_data", "a_socket_that_windows_has", "has_a_windows_branch",
                     "already_gated", "already_ignored", "mentions_it_in_a_comment"):
            self.assertNotIn(name, marked_names(out), name)

    def test_the_stand_in_helper_is_not_gated_and_its_callers_are(self):
        _, out = run(self.root)
        self.assertNotIn("stand_in", marked_names(out))
        self.assertIn("calls_the_script_helper", marked_names(out))

    def test_each_mark_is_one_line_added_above_the_test_attribute_and_nothing_else_changes(self):
        before = read(self.root)
        code, out = run(self.root, "--do")
        after = read(self.root)
        self.assertIn("written: 5 lines added", out)
        old, new = before.splitlines(), after.splitlines()
        self.assertEqual(len(new), len(old) + 5)
        # take the added lines away and the file is what it was
        rest = []
        for i, line in enumerate(new):
            if line.strip() == "#[cfg(unix)]" and new[i + 1].strip() == "#[test]" and not (i and new[i - 1].strip() == "#[test]"):
                continue
            rest.append(line)
        self.assertEqual(rest, old)
        # the attribute is above `#[test]`, with the indent of it
        self.assertIn("    #[cfg(unix)]\n    #[test]\n    fn runs_sh_c()", after)

    def test_a_second_run_marks_nothing(self):
        run(self.root, "--do")
        once = read(self.root)
        code, out = run(self.root, "--check")
        self.assertEqual(code, 0, out)
        self.assertIn("0 marks", out)
        run(self.root, "--do")
        self.assertEqual(read(self.root), once)

    def test_check_exits_1_while_something_is_left_to_mark(self):
        code, _ = run(self.root, "--check")
        self.assertEqual(code, 1)

    def test_a_file_with_windows_line_ends_keeps_them(self):
        root = make_crate({"src/main.rs": MAIN, "src/sample.rs": SAMPLE}, eol="\r\n")
        self.addCleanup(shutil.rmtree, root, True)
        run(root, "--do")
        text = read(root)
        self.assertEqual(text.count("\n"), text.count("\r\n"))
        self.assertIn("    #[cfg(unix)]\r\n    #[test]\r\n    fn runs_sh_c()", text)

    def test_only_limits_the_files(self):
        _, out = run(self.root, "--only", "no_such_file")
        self.assertIn("0 marks", out)


class Errors(unittest.TestCase):
    def setUp(self):
        self.root = make_crate({"src/main.rs": MAIN, "src/sample.rs": SAMPLE})
        self.addCleanup(shutil.rmtree, self.root, True)
        lines = SAMPLE.splitlines()
        self.plain_line = next(i for i, line in enumerate(lines, 1) if "assert_eq!(plain_helper(), 1);" in line)

    def log(self, text):
        path = os.path.join(self.root, "errors.txt")
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(text)
        return path

    def test_an_error_in_a_test_marks_the_test_in_the_short_form(self):
        path = self.log(f"src/sample.rs:{self.plain_line}:9: error[E0433]: failed to resolve: use of undeclared crate or module `libc`\n")
        code, out = run(self.root, "--errors", path, "--do")
        self.assertEqual(marked_names(out), ["plain"], out)
        self.assertIn("    #[cfg(unix)]\n    #[test]\n    fn plain()", read(self.root))

    def test_an_error_in_the_long_form_is_read_by_its_arrow(self):
        path = self.log(f"error[E0599]: no method named `mode` found\n  --> src/sample.rs:{self.plain_line}:20\n   |\n")
        _, out = run(self.root, "--errors", path)
        self.assertEqual(marked_names(out), ["plain"], out)

    def test_an_error_outside_test_code_is_told_and_not_marked(self):
        path = self.log("src/sample.rs:2:5: error: something in the product\n")
        _, out = run(self.root, "--errors", path)
        self.assertEqual(marked_names(out), [], out)
        self.assertIn("a port, not a mark", out)

    def test_an_error_inside_a_gate_stays_and_is_told(self):
        line = next(i for i, text in enumerate(SAMPLE.splitlines(), 1) if "fn already_gated" in text) + 1
        path = self.log(f"src/sample.rs:{line}:9: error: x\n")
        _, out = run(self.root, "--errors", path)
        self.assertIn("gated already", out)


class Names(unittest.TestCase):
    def setUp(self):
        self.root = make_crate({"src/main.rs": MAIN, "src/sample.rs": SAMPLE})
        self.addCleanup(shutil.rmtree, self.root, True)

    def names(self, text):
        path = os.path.join(self.root, "names.txt")
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(text)
        return path

    def test_a_test_with_a_reason_is_ignored_on_windows_with_the_reason_and_one_without_is_for_a_unix(self):
        path = self.names("sample::tests::plain\tthe path of a pane has a colon\nsample::tests::uses_libc\n# a comment\n")
        _, out = run(self.root, "--names", path, "--do")
        text = read(self.root)
        self.assertIn('    #[cfg_attr(windows, ignore = "the path of a pane has a colon")]\n    #[test]\n    fn plain()', text)
        self.assertIn("    #[cfg(unix)]\n    #[test]\n    fn uses_libc()", text)

    def test_a_name_that_is_not_a_test_is_told(self):
        path = self.names("sample::tests::there_is_no_such_test\n")
        _, out = run(self.root, "--names", path)
        self.assertIn("no such test", out)

    def test_a_test_that_is_marked_already_is_left_alone(self):
        path = self.names("sample::tests::already_gated\tx\n")
        _, out = run(self.root, "--names", path)
        self.assertIn("0 marks", out)


class Imports(unittest.TestCase):
    def test_a_name_that_a_file_brings_in_from_std_os_unix_is_a_unix_name_in_that_file_and_an_extension_trait_by_its_methods(self):
        sample = (
            "#[cfg(test)]\nmod tests {\n"
            "    #[cfg(unix)]\n    use std::os::unix::fs::{symlink as link, PermissionsExt};\n"
            "    #[test]\n    fn a_link() { link(\"a\", \"b\").unwrap(); }\n"
            "    #[test]\n    fn a_mode() { let m = std::fs::metadata(\".\").unwrap().permissions().mode(); let _ = m; }\n"
            "    #[test]\n    fn neither() { let m = Some(1).map(|x| x); let _ = m; }\n"
            "}\n"
        )
        root = make_crate({"src/main.rs": "mod sample;\nfn main() {}\n", "src/sample.rs": sample})
        self.addCleanup(shutil.rmtree, root, True)
        _, out = run(root)
        self.assertEqual(sorted(marked_names(out)), ["a_link", "a_mode"], out)


class ModulePaths(unittest.TestCase):
    def test_a_helper_that_a_test_module_imports_from_a_sibling_is_found_and_the_name_that_two_files_have_is_not_mixed_up(self):
        files = {
            "src/main.rs": "mod acp;\nmod other;\nfn main() {}\n",
            "src/acp.rs": "#[cfg(test)]\nmod tests;\n",
            "src/acp/tests.rs": "mod helpers;\nmod uses;\n",
            "src/acp/tests/helpers.rs": "pub fn script() -> &'static str { \"#!/bin/sh\\nexit 0\\n\" }\npub fn lock() {}\n",
            "src/acp/tests/uses.rs": (
                "use super::helpers::{lock, script};\n"
                "#[test]\nfn takes_the_script() { assert!(script().len() > 1); }\n"
                "#[test]\nfn takes_the_lock() { lock(); }\n"
            ),
            "src/other.rs": "#[cfg(test)]\nmod tests {\n    fn lock() {}\n    #[test]\n    fn locks_its_own() { lock(); }\n}\n",
        }
        root = make_crate(files)
        self.addCleanup(shutil.rmtree, root, True)
        _, out = run(root)
        self.assertEqual(marked_names(out), ["takes_the_script"], out)


if __name__ == "__main__":
    unittest.main()
