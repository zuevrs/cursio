//! Text that is not ASCII, put through what makes what an agent said safe for a screen (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn what_an_agent_said_is_made_safe_for_a_screen_between_letters() {
    hostile::each_cut(12, |text, most| {
        let out = tidy(text, most);
        assert!(out.chars().count() <= most && !out.chars().any(char::is_control), "{out:?}");
        let one = first_line_of(&format!("{text}\n{text}"));
        assert!(!one.contains('\n') && one.chars().count() <= 200, "{one:?}");
    });
}
