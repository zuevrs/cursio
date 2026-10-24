//! Text that is not ASCII, put through what makes one line of a message (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn what_a_message_says_is_one_line_in_ninety_letters() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), text.repeat(40), format!("{text}\n{text}")] {
            let out = one_line(&said);
            assert!(!out.contains('\n') && out.chars().count() <= 90, "{} letters", out.chars().count());
            hostile::assert_cut_whole(&said, 90, &out);
        }
    });
}
