//! When the rows of the tools open: the logic of the light line (`turn::opens`). A call that failed is a row like the rest (Cursor's way,
//! `fix7_thread_look`: no red `exit N`, no `Failed`, no red line under it; the quiet `exit N` at the end of a command's row is `build215`'s,
//! `tests/command_exit.rs`), so what it printed is one press away.
//! The drawing of it is in `window_tests/light_rows.rs`.

use super::*;
use turn::opens;

fn said(text: &str) -> Detail {
    Detail::Output(text.to_string())
}

// Cursor's way (fix7_thread_look): a failure is not drawn red, and the line that a failed row said of itself is gone, so a row that
// printed only that line opens to it like every other row.
#[test]
fn a_row_opens_to_anything_it_printed_and_a_row_that_printed_nothing_has_no_chevron() {
    let cases: [(&str, Vec<Detail>, bool); 10] = [
        ("nothing was printed", vec![], false),
        ("only empty lines were", vec![said(""), said("  ")], false),
        ("a line that went well", vec![said("test result: ok")], true),
        ("a diff", vec![Detail::File("a.rs".into()), Detail::Added("x".into())], true),
        // The row says nothing of how it ended, so one line of a failure is more than the row says.
        ("one line, and the call failed", vec![said("boom")], true),
        ("one line and a code", vec![said("boom"), Detail::Exit(1)], true),
        ("a code alone has no line to open to", vec![Detail::Exit(2)], false),
        ("two lines", vec![said("one"), said("two")], true),
        ("a line and some that were left out", vec![said("boom"), Detail::Left(3)], true),
        ("nothing to say a line of, but a head of a file", vec![Detail::File("a.rs".into())], true),
    ];
    for (name, details, expected) in cases {
        assert_eq!(opens(&details), expected, "{name}");
    }
}
