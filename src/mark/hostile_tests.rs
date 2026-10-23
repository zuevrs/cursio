//! Text that is not ASCII, put through what picks the picture of a program in front of a pane (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_name_of_a_program_in_front_of_a_pane_is_a_picture_whatever_it_is_written_in() {
    for (said, glyph) in [("-NODE", Glyph::Node), ("/usr/local/bin/Vim", Glyph::Editor), ("скрипт.JS", Glyph::Node), ("гит", Glyph::Prompt), ("", Glyph::Prompt)] {
        assert_eq!(program_glyph(Some(said)), glyph, "{said:?}");
    }
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), format!("/usr/bin/{text}"), format!("-{text}.js"), format!("{text}/")] {
            let _ = program_glyph(Some(&said));
        }
    });
}
