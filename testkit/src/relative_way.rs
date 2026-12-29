//! A way to a folder that does not start at the root, for the tests that hold a program in such a place to be no place to look for it.

use std::path::{Path, PathBuf};

/// A way to `target` that does not start at the root, from where the tests run: `../../tmp/x`. What it names is the same folder.
pub fn from_here(target: &Path) -> PathBuf {
    let here = std::env::current_dir().unwrap();
    let mut way = PathBuf::new();
    for _ in 1..here.components().count() {
        way.push("..");
    }
    way.join(target.strip_prefix("/").unwrap())
}
