//! Text that is not ASCII, put through what makes the line of a tab of the sidebar (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn what_was_said_in_the_sidebar_is_the_first_line_in_a_hundred_and_sixty_letters() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), text.repeat(60), format!("\n\n{text}\n{text}")] {
            let out = one_line(&said);
            assert!(!out.contains('\n') && out.chars().count() <= 160, "{} letters", out.chars().count());
            hostile::assert_cut_whole(&said, 160, &out);
        }
    });
}
