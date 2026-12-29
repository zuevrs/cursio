//! Text that is not ASCII, put through what makes a line of the screen report (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_line_of_the_screen_report_is_one_line_in_so_many_letters() {
    hostile::each_cut(12, |text, most| {
        let out = one_line(text, most);
        assert!(!out.contains('\n'), "{out:?}");
        hostile::assert_cut(text, most, &out);
    });
}
