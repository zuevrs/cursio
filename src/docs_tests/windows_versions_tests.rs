//! Which Windows the page for Windows says Cursio runs on, read against what the same page says has been run.

/// The text of the page, with one kind of line end.
fn page() -> String {
    let path = crate::testkit::tree::root().join("docs/WINDOWS.md");
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("docs/WINDOWS.md: {error}")).replace("\r\n", "\n")
}

#[test]
fn the_page_for_windows_does_not_open_by_saying_that_cursio_runs_on_windows_10_where_it_says_that_no_run_there_is_written_down() {
    let page = page();
    // Mended to the new fact (b4370): the page said "Nobody has run it on Windows 10", which no file of the repository can say. It says now that no run
    // on Windows 10 is written down in the page of the Windows image, which the repository shows (`win_image_tests::readme` holds the link to it).
    assert!(page.contains("No run on Windows 10 is written down"), "the part that says what was run has changed: mend this test with it");
    let opening = page.split("\n## ").next().unwrap_or_default();
    assert!(!opening.contains("runs on Windows 10"), "the page opens with a Windows that nobody has run it on: {opening}");
}
