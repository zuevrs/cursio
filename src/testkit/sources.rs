//! Tests only: the source files of the program, read ONCE for the whole test program.
//!
//! The lints that look at the code (the bounds of time, the bare waits, the words of the folders) each walked `src` and read every file for itself, so a
//! test program that runs them all read the tree once for each of them, and a machine that scans every file that is opened (a laptop with a virus
//! scanner, a Mac that indexes) paid for every read: the lint of the bounds of time took 16 s alone on a quiet laptop and ten times that on a busy one,
//! a part of it in the reading of four thousand files. `rust_files` reads the tree on the first ask, and every later ask, from any test, has the same
//! texts; `files_read` says how many files were read, so that a test can pin that the tree is read once and not once for each lint.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How many files of the tree this test program has read, in all.
static READ: AtomicUsize = AtomicUsize::new(0);

/// Every `.rs` file under the workspace source folders, by its path from the crate's folder (`/` between the parts) and its text. A file that is not text is left out.
pub fn rust_files() -> &'static BTreeMap<String, String> {
    static TREE: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    TREE.get_or_init(|| {
        let root = crate::testkit::tree::root();
        let mut into = BTreeMap::new();
        for path in ["src", "core/src", "testkit/src"] {
            walk(&root.join(path), root, &mut into);
        }
        if let Ok(crates) = std::fs::read_dir(root.join("crates")) {
            for member in crates.flatten() {
                walk(&member.path().join("src"), root, &mut into);
            }
        }
        into
    })
}

/// The same files as `rust_files`, in the order that a walk of the folders gives them, each folder's entries by name: the files of a folder come before
/// the file whose name begins with the folder's own (`links/apps.rs` before `links.rs`, where the order of the paths as words has `links.rs` first). The
/// lints that took the tree by walking it have their findings in this order, and take it from here in the same.
pub fn by_path() -> &'static [(&'static str, &'static str)] {
    static ORDERED: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    ORDERED.get_or_init(|| {
        let mut all: Vec<(&'static str, &'static str)> = rust_files().iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
        all.sort_by(|a, b| Path::new(a.0).cmp(Path::new(b.0)));
        all
    })
}

/// How many files of the tree this test program has read: the same number after any number of asks.
pub fn files_read() -> usize {
    READ.load(Ordering::Relaxed)
}

fn walk(dir: &Path, root: &Path, into: &mut BTreeMap<String, String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for path in entries.filter_map(|entry| entry.ok().map(|entry| entry.path())) {
        if path.is_dir() {
            walk(&path, root, into);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            READ.fetch_add(1, Ordering::Relaxed);
            if let (Ok(text), Ok(relative)) = (std::fs::read_to_string(&path), path.strip_prefix(root)) {
                into.insert(relative.to_string_lossy().replace('\\', "/"), text);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tree_is_read_once_however_many_ask_and_every_ask_has_the_same_texts() {
        let first = rust_files();
        let read = files_read();
        assert!(first.contains_key("src/main.rs"), "the tree has no src/main.rs: {:?}", first.keys().take(5).collect::<Vec<_>>());
        assert!(read >= first.len() && first.len() > 1_000, "{} files kept of {read} read", first.len());
        for _ in 0..3 {
            assert!(std::ptr::eq(first, rust_files()), "an ask after the first was given a tree of its own");
        }
        assert_eq!(files_read(), read, "the tree was read again by an ask after the first");
        assert!(first["src/testkit/sources.rs"].contains("fn rust_files"), "the text of a file is the file's");
    }

    #[test]
    fn the_files_in_the_order_of_a_walk_are_the_same_files_and_a_folder_comes_before_the_file_that_is_named_like_it() {
        let order = by_path();
        assert_eq!(order.len(), rust_files().len());
        assert!(order.iter().all(|(path, text)| rust_files()[*path] == *text), "the texts are the files'");
        let at = |path: &str| order.iter().position(|(file, _)| *file == path).unwrap_or_else(|| panic!("{path} is not in the tree"));
        assert!(at("src/links/apps.rs") < at("src/links.rs"), "the files of a folder come before the file that has its name");
        assert!(order.windows(2).all(|pair| Path::new(pair[0].0) < Path::new(pair[1].0)), "in the order of the walk, and none twice");
        assert!(std::ptr::eq(order, by_path()), "the order is made once");
    }

    #[test]
    fn the_lints_that_look_at_the_whole_tree_take_it_from_here_and_none_walks_the_folders_for_itself() {
        // Each of them that walks `src` and opens every file is a read of the tree more in a test program that runs them all.
        let lints = ["src/clock_rules.rs", "src/look_rules.rs", "src/wall_clock_bound_tests.rs", "src/words_test.rs"];
        let files = rust_files();
        let walking: Vec<String> = lints
            .iter()
            .flat_map(|lint| {
                let text = files.get(*lint).unwrap_or_else(|| panic!("{lint} is no file of the program: take it out of the list"));
                text.lines().enumerate().filter(|(_, line)| line.contains("read_dir(")).map(move |(at, _)| format!("{lint}:{}", at + 1))
            })
            .collect();
        assert!(walking.is_empty(), "these walk the folders of the tree and read the files for themselves: take the tree from `testkit::sources::rust_files`: {walking:?}");
    }
}
