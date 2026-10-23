//! Text that is not ASCII, put through what clips the reply of a tool (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_reply_of_a_tool_is_clipped_between_letters_and_says_how_many_are_left() {
    hostile::each_cut(12, |text, most| {
        let out = clip_to(text, most);
        let letters = text.chars().count();
        if letters <= most {
            assert_eq!(out, text);
        } else {
            let kept: String = text.chars().take(most).collect();
            assert!(out.starts_with(&kept) && out.ends_with(&format!("({} more characters; ask for less)", letters - most)), "{out:?}");
        }
    });
}
