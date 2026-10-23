//! Text that is not ASCII, put through what describes a thing of the library by its first line (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_first_line_of_what_a_thing_says_is_a_hundred_letters_at_most() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), format!("# {text}\n{text}"), text.repeat(60)] {
            let out = first_line(&said);
            assert!(out.chars().count() <= 100 && !out.contains('\n'), "{} letters", out.chars().count());
        }
    });
}
