//! A Markdown file is set as one page, up to a quarter of a megabyte given to the library in one piece, and a file that is not the person's own (a clone, a download, a plugin) may hold
//! a line of thousands of nested marks (`- - - ...`): the library reads those in a time that grows with the cube of their number, so such a file was a page that never came and a thread
//! that never rested. The page now has the marks past the eighth of a line set as plain text, as a Thread does (`marks_tamed`), and the raw lines of the file are not touched.

use super::lines::page_of;
use crate::chat_ui::marks_tamed;
use crate::testkit::mutate::thread_cpu_time;
use markdown::{ParseOptions, to_mdast};
use std::borrow::Cow;
use std::path::Path;
use std::time::Duration;

/// More than this of one thread's CPU time for the library to read the page is a fault; the page of a quarter of a megabyte of capped lines takes it tens of milliseconds.
const MOST: Duration = Duration::from_millis(1500);

#[test]
fn a_file_of_nested_marks_is_a_page_that_the_library_reads_at_once_and_all_its_words_are_there() {
    for (what, body) in [
        ("bullets on one line", format!("# Title\n\n{}end\n", "- ".repeat(100_000))),
        ("quotes after a lone carriage return", format!("# Title\r{}end\r", "> ".repeat(60_000))),
        ("numbers on one line", format!("{}end", "1. ".repeat(60_000))),
        ("two thousand lines of sixty marks", (0..2000).map(|_| format!("{}x", "- ".repeat(60))).collect::<Vec<_>>().join("\n")),
    ] {
        assert!(body.len() <= 256 * 1024, "{what}: a page is a file of at most a quarter of a megabyte");
        let page = page_of(Path::new("README.md"), &body, false).unwrap_or_else(|| panic!("{what}: a Markdown file that was read whole is a page"));
        let begun = thread_cpu_time();
        let tree = to_mdast(&page, &ParseOptions::gfm());
        let cpu = thread_cpu_time().saturating_sub(begun);
        assert!(tree.is_ok(), "{what}: the library reads the page");
        assert!(cpu < MOST, "{what}: {cpu:?} for {} bytes", page.len());
        assert!(matches!(marks_tamed(&page), Cow::Borrowed(_)), "{what}: no line of the page is left past the cap");
        // The words are all there: the backslashes that the cap put in are all that was added, and the file has none of its own.
        assert_eq!(page.replace('\\', ""), body, "{what}");
    }
}

#[test]
fn a_page_that_is_within_the_cap_is_the_file_as_it_is() {
    let body = "# Title\r\n\r\n- one\r\n  - two\r\n    - three\r\n\r\n> quoted\r\n> > twice\r\n\r\n1. first\r\n2. second\r\n";
    assert_eq!(page_of(Path::new("notes.md"), body, false).as_deref(), Some(body));
}

#[test]
fn a_file_that_makes_the_library_panic_is_a_page_of_the_lines_it_is_written_in() {
    let mut options = ParseOptions::gfm();
    options.constructs.math_text = true;
    options.constructs.math_flow = true;
    let words = |text: &str| text.chars().filter(|letter| letter.is_alphanumeric()).collect::<String>();
    // Each is a text that the library panics on (`library_safe`); a window that held one of them in a README went with it.
    for (what, body) in [
        ("a fence in a bullet, then a numbered item", "# Title\n\n- ~~~\n2)"),
        ("a script tag in a bullet of steps, then a numbered item", "Steps:\n\n* <script src=\"x\">\n1. do it\n"),
        ("a table, then a bullet of dashes", "| a | b |\n|---|---|\n| 1 | 2 |\n* --"),
        ("dashes under dashes", "y\n-\n--\ny\n-"),
    ] {
        let page = page_of(Path::new("README.md"), body, false).unwrap_or_else(|| panic!("{what}: a Markdown file that was read whole is a page"));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| to_mdast(&page, &options))).is_ok(), "{what}: the library reads the page");
        assert_eq!(words(&page), words(body), "{what}: every word of the file is on the page");
    }
}
