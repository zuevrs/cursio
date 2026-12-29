//! Tests only: where the source tree is, for a test that reads a file of it (a lint over `src`, `bundle.sh`, `.github/workflows/ci.yml`, a table next to the code).
//!
//! `env!("CARGO_MANIFEST_DIR")` is the folder the program was BUILT in, written into the test program. A test program that was built on one computer and
//! is run on another (a built archive of the tests, or a build kept for a tree that has since moved on) looks for its files at a path that is not there, and
//! its lints fail with no fault of the code. `root` takes the folder from the variable `CURSIO_TREE` first, which says where the tree is on the computer that
//! runs the tests, and falls back on `repo::repo_root`, which finds the checkout when the test runs, so a plain `cargo test` reads what it always read. A test takes the tree from here and never from
//! `env!` itself. The last test of this file lists the ones that do, but only in a run that sets the variable, which is a run of an archive on another computer:
//! the one run where a read of the folder of the build is a fault. A plain run does not look, so no landing of anyone's fails for a test written the old way.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The variable that says where the tree is when it is not where the test program was built.
pub const VARIABLE: &str = "CURSIO_TREE";

/// The folder of the tree: the one that `CURSIO_TREE` names when it names one, and the checkout that `repo_root` finds when it does not. Read on the
/// first ask, so every test of a run has the same folder.
pub fn root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| chosen(std::env::var_os(VARIABLE), super::repo::repo_root()))
}

/// Keep one copy per fixture for the lifetime of the test process. Many tests borrow slices of the same reference or source file.
pub fn read(relative: &'static str) -> &'static str {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};

    static FILES: LazyLock<Mutex<HashMap<&'static str, &'static str>>> = LazyLock::new(Default::default);
    if let Some(&text) = FILES.lock().unwrap().get(relative) {
        return text;
    }
    let path = root().join(relative);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    FILES.lock().unwrap().entry(relative).or_insert_with(|| text.leak())
}

/// The choice itself, apart from the process's own variables so that a test can try each case without setting one that other tests read: the variable first
/// when it names something (a variable that is set to nothing is the same as none, as a shell leaves it), the checkout that `repo_root` found second.
fn chosen(variable: Option<OsString>, found: &Path) -> PathBuf {
    match variable {
        Some(folder) if !folder.is_empty() => PathBuf::from(folder),
        _ => found.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    #[test]
    fn repeated_reads_share_the_same_fixture() {
        let first = read("Cargo.toml");
        assert_eq!(first, std::fs::read_to_string(root().join("Cargo.toml")).unwrap());
        assert!(std::ptr::eq(first, read("Cargo.toml")));
    }

    #[test]
    fn the_variable_comes_first_and_the_checkout_that_was_found_second_and_an_empty_variable_is_none() {
        let found = Path::new("/where/the/checkout/was/found");
        assert_eq!(chosen(Some("/where/the/tree/is/now".into()), found), PathBuf::from("/where/the/tree/is/now"));
        assert_eq!(chosen(None, found), PathBuf::from("/where/the/checkout/was/found"));
        assert_eq!(chosen(Some(OsString::new()), found), PathBuf::from("/where/the/checkout/was/found"));
    }

    #[test]
    fn a_file_of_the_tree_is_found_through_the_root_and_the_variable_moves_the_root_to_another_tree() {
        let manifest = std::fs::read_to_string(root().join("Cargo.toml")).expect("the root of the tree has a Cargo.toml");
        assert!(manifest.contains("name = \"cursio\""), "the root is not the tree of this program: {}", root().display());
        assert!(root().join("src/main.rs").is_file(), "src/main.rs is not in {}", root().display());
        // Another tree, as it stands on a computer that only runs the tests: the folder that the variable names is the one the files are read from, whatever
        // folder the program was built in, and a file that only it has is found there.
        let elsewhere = Scratch::new("tree-root");
        let there = elsewhere.create().to_path_buf();
        std::fs::write(there.join("Cargo.toml"), "[package]\nname = \"a-tree-that-was-copied\"\n").expect("a file in the other tree");
        let moved = chosen(Some(there.clone().into_os_string()), crate::testkit::repo::repo_root());
        assert_eq!(moved, there);
        let read = std::fs::read_to_string(moved.join("Cargo.toml")).expect("the file of the other tree");
        assert!(read.contains("a-tree-that-was-copied"), "the file read is not the other tree's: {read}");
        assert!(!moved.join("src/main.rs").exists(), "the other tree has no src/main.rs, so a read of the checkout came back");
    }

    /// The `file:line` of each line that reads the tree through the folder the program was built in. `repo_root` itself does, and a file put into the program while
    /// it is built (`include_str!`) is the build's own and is where the build looked.
    fn readers_of_the_built_path<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<String> {
        let needle = "env!(\"CARGO_MANIFEST_DIR\")";
        let mut reading = Vec::new();
        for (path, text) in files {
            if path == "src/testkit/repo.rs" {
                continue;
            }
            for (at, line) in text.lines().enumerate() {
                let included = line.contains("include_str!") || line.contains("include_bytes!");
                if line.contains(needle) && !included {
                    reading.push(format!("{path}:{}", at + 1));
                }
            }
        }
        reading
    }

    #[test]
    fn a_line_that_reads_the_tree_through_the_path_of_the_build_is_found_and_a_file_put_in_by_the_build_and_a_read_through_root_are_not() {
        let files = [
            ("src/old_tests.rs", "fn old() {\n    let tree = Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"docs\");\n}\n"),
            ("src/put_in_tests.rs", "const TEXT: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/docs/GUIDE.md\"));\n"),
            ("src/new_tests.rs", "fn new() {\n    let tree = crate::testkit::tree::root().join(\"docs\");\n}\n"),
            ("src/testkit/repo.rs", "find(told, run, from, Path::new(env!(\"CARGO_MANIFEST_DIR\")))\n"),
        ];
        assert_eq!(readers_of_the_built_path(files), vec!["src/old_tests.rs:2".to_string()]);
    }

    #[test]
    fn in_a_run_that_says_where_the_tree_is_every_test_that_reads_it_takes_the_folder_from_root() {
        let asked = std::env::var_os(VARIABLE).is_some_and(|folder| !folder.is_empty());
        if !asked {
            return;
        }
        let reading = readers_of_the_built_path(crate::testkit::sources::by_path().iter().copied());
        assert!(reading.is_empty(), "these read the tree through the folder the program was built in, which is not where the tree is on a computer that only runs it: take the folder from `testkit::tree::root()`: {reading:?}");
    }
}
