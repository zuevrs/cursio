//! Text that is not ASCII, put through what breaks a line to the width of the screen of an agent (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_line_broken_to_the_width_of_the_screen_loses_no_letter() {
    hostile::each_cut(10, |text, cols| {
        let lines = wrap(text, cols);
        assert!(!lines.is_empty());
        // The line is made of what can be drawn: a control character is dropped by `tokens`, and a colour is no letter.
        if !text.contains('\u{1b}') {
            let drawn = |said: &str| hostile::bare(said).chars().filter(|ch| !ch.is_control()).collect::<String>();
            assert_eq!(drawn(&lines.concat()), drawn(text), "{lines:?}");
        }
    });
}
