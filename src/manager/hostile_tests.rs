//! Text that is not ASCII, put through what shows what a pane said to the Manager (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn what_a_pane_said_is_one_line_in_so_many_letters() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), text.repeat(40), format!("\n  {text}\n{text}")] {
            let out = one_line_of(&said);
            assert!(!out.contains('\n') && out.chars().count() <= FEED_SAID, "{} letters", out.chars().count());
            let redacted = crate::report::redact(said.trim());
            hostile::assert_cut_whole(redacted.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default(), FEED_SAID, &out);
        }
    });
}
