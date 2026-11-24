//! The pattern that a line of text of a form has to match is said in the words of the rule that was broken, and one that is too long to be said whole is said cut. It is cut as
//! every text that a person reads is cut: between whole letters (`graphemes`), so that an `e` with its accent never loses the accent to the cut. The checking of a pattern is the
//! window's (a build with no window checks none), so the test is the window's too.

#[cfg(feature = "gui")]
use crate::acp::omp_form::{Answered, answered};
#[cfg(feature = "gui")]
use serde_json::json;

#[cfg(feature = "gui")]
#[test]
fn a_pattern_too_long_to_be_said_is_cut_between_letters_and_never_inside_one() {
    // The 39th char of this pattern is the `e` of a letter, and its accent is the 40th: a cut that counts chars keeps the `e` and drops the accent.
    let plain = "a".repeat(38);
    let page = format!("<form><input name=\"t\" pattern=\"{plain}e\u{301}{}\"></form>", "b".repeat(10));
    let Answered::Again { retry, .. } = answered(&page, None, &json!({"action": "accept", "content": {"q0": "x"}})) else {
        panic!("the answer does not match the pattern, so the field is asked again");
    };
    let said = &retry.again[0].1;
    let shown = &said[said.find(&plain).expect("the pattern is in the words that say the rule")..];
    assert!(
        shown == format!("{plain}\u{2026}") || shown == format!("{plain}e\u{301}\u{2026}"),
        "the cut is at the edge of a whole letter, with the mark of the cut after it: {shown:?}"
    );
}
