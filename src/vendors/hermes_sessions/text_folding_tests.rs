//! What the title of a session that `hermes sessions list` prints is, where the words of it are hostile (the audit `night_text_folding_and_unicode_search`): Hermes makes it of what was asked first
//! and a model may have had a hand in it, and it is drawn as a row of the Sessions list, so what turns a line round, or breaks it, does not get so far.

use super::*;

#[test]
fn the_title_of_a_session_leaves_no_character_that_turns_a_line_round() {
    for (what, cell) in [
        ("an override", "Fix \u{202e}gpj.exe now"),
        ("an embedding and its end", "Fix \u{202b}the\u{202c} bug"),
        ("an isolate and its end", "Fix \u{2066}the\u{2069} bug"),
    ] {
        let title = title_of(cell).unwrap_or_default();
        assert!(!title.is_empty(), "{what}: the rest of the words is still a title");
        assert!(!title.chars().any(crate::wire::is_turning), "{what}: {title:?}");
    }
    assert_eq!(title_of("Fix \u{202e}gpj").as_deref(), Some("Fix gpj"));
}

#[test]
fn the_title_of_a_session_is_one_line_and_a_line_separator_in_it_is_a_blank() {
    assert_eq!(title_of("one\u{2028}two\u{2029}three").as_deref(), Some("one two three"));
    assert_eq!(title_of("Fix\0number 1").as_deref(), Some("Fixnumber 1"), "a control character is left out, as it was");
}

#[test]
fn a_title_that_has_nothing_but_what_is_left_out_is_no_title() {
    assert_eq!(title_of("\u{202e}\u{2066}\u{2069}"), None);
    assert_eq!(title_of(" \u{2028} "), None);
    assert_eq!(title_of("\u{2014}"), None, "a dash is the title that is not made yet");
}
