//! Text that is not ASCII, put through what tidies the name of a tab (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn what_is_typed_as_the_name_of_a_tab_is_one_line_in_so_many_letters_or_nothing() {
    hostile::each_cut(0, |text, _| {
        for typed in [text.to_string(), format!("{text}{text}{text}"), format!("  {text}\n{text}\t"), text.repeat(40)] {
            match clean_name(&typed) {
                None => assert!(typed.chars().all(|ch| ch.is_whitespace() || ch.is_control() || is_unseen(ch)), "{typed:?} has something to read in it"),
                Some(name) => {
                    assert!(name.chars().count() <= MAX_NAME, "{} letters", name.chars().count());
                    assert!(name == name.trim() && !name.contains("  "), "{name:?}");
                    assert!(name.chars().all(|ch| !ch.is_control() && !is_unseen(ch) && !(ch.is_whitespace() && ch != ' ')), "{name:?}");
                }
            }
        }
    });
}
