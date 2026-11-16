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

/// Every `.rs` file under `src`, by its path from the crate's folder (`/` between the parts) and its text. A file that is not text is left out.
pub fn rust_files() -> &'static BTreeMap<String, String> {
    static TREE: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    TREE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut into = BTreeMap::new();
        walk(&root.join("src"), root, &mut into);
        into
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
}
