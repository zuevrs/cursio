//! Which files are tests of the window or fixtures: what they say is what they check, not what a person reads. The lints of the words and the lints of the engine's own
//! tests both ask it.

/// Files that are tests of the window or fixtures: what they say is what they check, not what a person reads.
pub fn is_test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == "tests.rs" || name.ends_with("_tests.rs") || path.contains("/tests/") || path.contains("/window_tests/")
}
