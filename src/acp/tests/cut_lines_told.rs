//! A line of a change that is longer than a card keeps of a line is held cut (`cut`, with an ellipsis for its end), and what reads the change back (`Detail::is_cut_short`) must say so for
//! exactly those lines: a change that is put back from one would write its head and the ellipsis into the person's file. This holds the two ends together, from the lines `diff_lines` makes.

use crate::acp::transcript::{Detail, MOST_LINE, diff_lines};

/// A line of source of more than 200 characters.
fn long_line() -> String {
    format!("let table = [{}];", (0..60).map(|n| n.to_string()).collect::<Vec<_>>().join(", "))
}

#[test]
fn a_line_over_the_limit_is_told_cut_and_a_line_within_it_is_not() {
    let long = long_line();
    let details = diff_lines(&format!("one\n{long}\nthree\n"), "one\nthree\n");
    let taken_out: Vec<&Detail> = details.iter().filter(|detail| matches!(detail, Detail::Removed(_))).collect();
    assert_eq!(taken_out.len(), 1, "{details:?}");
    assert!(taken_out[0].is_cut_short(), "{taken_out:?}");

    // A line of exactly the limit is held whole, and so is every line of an ordinary change.
    let edge = "e".repeat(MOST_LINE);
    let details = diff_lines(&format!("one\n{edge}\nthree\n"), "one\nthree\n");
    assert!(details.iter().any(|detail| matches!(detail, Detail::Removed(line) if *line == edge)), "{details:?}");
    assert!(details.iter().all(|detail| !detail.is_cut_short()), "{details:?}");
    let details = diff_lines("one\ntwo\nthree\n", "one\nTWO\nthree\n");
    assert!(details.iter().all(|detail| !detail.is_cut_short()), "{details:?}");
}

// The reader of a change that puts it back is the window's (`chat_tools`), which the headless build does not have.
#[cfg(feature = "gui")]
#[test]
fn a_change_that_was_told_with_a_cut_line_is_not_put_back_from_it() {
    let long = long_line();
    let details = diff_lines(&format!("one\n{long}\nthree\n"), "one\nthree\n");
    let hunk = crate::chat_tools::hunks_from_details(Some("a.rs"), &details).remove(0);
    let error = crate::chat_tools::patch_content_with_hunk("one\nthree\n", "a.rs", &hunk, true).unwrap_err();
    assert!(error.contains("too long"), "{error}");
}
