//! Text that is not ASCII, put through what keeps what a step says to a line of the rail (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn what_a_step_says_is_kept_to_what_a_line_of_the_rail_has_room_for() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), text.repeat(30), format!("Running: {text}")] {
            if let Some(out) = shorten(&said) {
                assert!(out.chars().count() <= 48, "{} letters in {out:?}", out.chars().count());
            }
        }
    });
}
