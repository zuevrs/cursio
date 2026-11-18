//! Which Windows the page for Windows says Cursio runs on, read against what the same page says has been run.
use std::path::Path;

/// The text of the page, with one kind of line end.
fn page() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/WINDOWS.md");
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("docs/WINDOWS.md: {error}")).replace("\r\n", "\n")
}

#[test]
fn the_page_for_windows_does_not_open_by_saying_that_cursio_runs_on_windows_10_where_it_says_that_nobody_has_run_it_there() {
    let page = page();
    assert!(page.contains("Nobody has run it on Windows 10"), "the part that says what was run has changed: mend this test with it");
    let opening = page.split("\n## ").next().unwrap_or_default();
    assert!(!opening.contains("runs on Windows 10"), "the page opens with a Windows that nobody has run it on: {opening}");
}
