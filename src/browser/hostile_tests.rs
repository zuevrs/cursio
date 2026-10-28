//! Text that is not ASCII, put through what shortens the text of a page (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_text_of_a_page_is_one_line_with_no_control_character_whatever_it_is_written_in() {
    hostile::each_cut(0, |text, _| {
        let out = squash(text);
        assert!(!out.chars().any(char::is_control) && !out.contains("  ") && out == out.trim(), "{out:?}");
        // fix107 s4: this pin said that only the controls go. The nine characters that turn a line round (`wire::is_turning`) go too, for a
        // title or a name of a page that has one reads as another text than the one that is there.
        let without: String = text.chars().filter(|ch| !ch.is_control() && !crate::wire::is_turning(*ch)).collect();
        assert_eq!(hostile::bare(&out), hostile::bare(&without));
        assert!(!out.chars().any(crate::wire::is_turning), "{out:?}");
    });
}

#[test]
fn the_text_of_a_page_has_none_of_the_nine_characters_that_turn_a_line_round() {
    // The embeddings and the overrides (202a to 202e) and the isolates (2066 to 2069), one by one: the text reads as it is written.
    for turning in ('\u{202a}'..='\u{202e}').chain('\u{2066}'..='\u{2069}') {
        assert_eq!(squash(&format!("pay{turning}ment {turning}due{turning}")), "payment due", "{turning:?} is not shown");
    }
    // A title that spells one thing from the left and another from the right, as the page gives it.
    assert_eq!(squash("Invoice \u{202e}gpj.exe\u{202c}\u{2066}"), "Invoice gpj.exe");
    // What has none of them, in any script, is said as it was.
    assert_eq!(squash("  \u{442}\u{435}\u{441}\u{442}\t\u{1f600}\n x "), "\u{442}\u{435}\u{441}\u{442} \u{1f600} x");
}

#[test]
fn a_text_is_shortened_between_letters_to_so_many() {
    hostile::each_cut(12, |text, most| hostile::assert_cut(text, most, &shorten(text, most)));
}
