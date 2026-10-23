//! Text that is not ASCII, put through what shortens what the control reply says (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_text_clipped_for_the_control_reply_is_one_line_in_so_many_letters() {
    hostile::each_cut(12, |text, width| {
        let out = clip(text, width);
        assert!(!out.contains('\n') && !out.contains("  "), "{out:?}");
        hostile::assert_cut(text, width, &out);
    });
}
