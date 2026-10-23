//! Text that is not ASCII, put through what shows a line a program said (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_line_that_a_program_said_is_shown_with_no_control_character() {
    hostile::each_cut(0, |text, _| {
        let out = one_line(text);
        assert!(!out.chars().any(char::is_control) && out == out.trim(), "{out:?}");
    });
}
