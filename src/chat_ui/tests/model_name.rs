//! The name of a model in a row of its list, when the row has no room for all of it (`fix204` t6, b920): `model_name::shown` gives the name whole where it fits and
//! otherwise its head up to the end of the last WHOLE cluster of letters that fits with the ellipsis after it (`graphemes::head`, never a family of emoji torn in two
//! or a letter parted from its accents), and `tip_for` is what the row's tooltip says then: the whole name. The width is the window's own text measure in a window and a
//! stand-in here: ten points for every `char`, so a room of 100 holds ten of them. Pure: no window and no agent.

use crate::chat_ui::model_name::{shown, tip_for};

/// Ten points for each `char`: a letter, a mark that is put on a letter, a joiner, the ellipsis.
fn ten_a_char(text: &str) -> f32 {
    text.chars().count() as f32 * 10.0
}

const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";

#[test]
fn a_name_that_fits_is_whole_and_one_that_does_not_is_cut_at_the_end_with_an_ellipsis() {
    let fits = shown("Sonnet 4.5", 100.0, &ten_a_char);
    assert_eq!((fits.text.as_str(), fits.whole), ("Sonnet 4.5", true));
    let exact = shown(&"m".repeat(10), 100.0, &ten_a_char);
    assert_eq!((exact.text.len(), exact.whole), (10, true), "a name that fills the room exactly is whole");
    let ninety = shown(&"m".repeat(90), 100.0, &ten_a_char);
    assert_eq!((ninety.text.as_str(), ninety.whole), ("mmmmmmmmm\u{2026}", false), "nine letters and the ellipsis make the ten that fit");
    assert!(ten_a_char(&ninety.text) <= 100.0);
    let empty = shown("", 100.0, &ten_a_char);
    assert_eq!((empty.text.as_str(), empty.whole), ("", true));
}

#[test]
fn a_family_of_emoji_is_never_torn_by_the_cut() {
    // Five `char`s each (three people and two joiners): with the ellipsis, one family makes six of the ten that fit and a second would make eleven.
    let name = FAMILY.repeat(30);
    let cut = shown(&name, 100.0, &ten_a_char);
    assert_eq!(cut.text, format!("{FAMILY}\u{2026}"), "one whole family and the ellipsis");
    assert!(!cut.whole);
    // The room of nine `char`s cannot hold a second family either, and the cut never ends in a joiner.
    for room in [60.0, 70.0, 90.0, 100.0, 110.0] {
        let cut = shown(&name, room, &ten_a_char);
        let head = cut.text.trim_end_matches('\u{2026}');
        assert!(!head.ends_with('\u{200d}'), "{room}: a joiner is left at the end: {:?}", cut.text);
        assert_eq!(head.chars().count() % 5, 0, "{room}: whole families only: {:?}", cut.text);
    }
}

#[test]
fn a_letter_is_never_parted_from_its_accents_and_a_word_of_hebrew_is_cut_in_its_own_order() {
    // Two `char`s each: a letter and the mark that is put on it.
    let accents = "e\u{301}".repeat(30);
    let cut = shown(&accents, 100.0, &ten_a_char);
    assert_eq!(cut.text, format!("{}\u{2026}", "e\u{301}".repeat(4)), "four letters with their accents are eight chars, and the ellipsis makes nine of the ten that fit");
    // A line of Hebrew with points: written from the right, stored from its first letter. The cut keeps the first letters (they stand at the right) and the ellipsis comes last.
    let hebrew = "\u{5e9}\u{5b8}\u{5c1}\u{5dc}\u{5d5}\u{5b9}\u{5dd} \u{5e2}\u{5d5}\u{5dc}\u{5dd} \u{5d2}\u{5d3}\u{5d5}\u{5dc}".repeat(3);
    let cut = shown(&hebrew, 100.0, &ten_a_char);
    assert!(!cut.whole && cut.text.ends_with('\u{2026}'), "{:?}", cut.text);
    let head = cut.text.trim_end_matches('\u{2026}');
    assert!(hebrew.starts_with(head), "the head is the beginning of the name: {head:?}");
    let next = hebrew[head.len()..].chars().next().expect("what was cut");
    assert!(!('\u{591}'..='\u{5c7}').contains(&next), "no point is left that belongs to the last letter kept: {next:?}");
    assert!(ten_a_char(&cut.text) <= 100.0, "{:?}", cut.text);
}

#[test]
fn the_ellipsis_does_not_follow_a_space_or_a_mark_of_punctuation_and_a_room_too_small_for_a_letter_says_the_ellipsis() {
    // `ab cd` in a room of four `char`s: `ab ` and the ellipsis would be four, and a space before the ellipsis is not kept.
    let cut = shown("ab cd ef", 40.0, &ten_a_char);
    assert_eq!(cut.text, "ab\u{2026}");
    let cut = shown("gpt-5-codex-max-high", 130.0, &ten_a_char);
    assert_eq!(cut.text, "gpt-5-codex\u{2026}", "a dash that the cut leaves at the end is not kept");
    let none = shown("Sonnet 4.5", 5.0, &ten_a_char);
    assert_eq!((none.text.as_str(), none.whole), ("\u{2026}", false), "where not even a letter fits, the row says that there is more");
}

#[test]
fn the_tooltip_of_a_cut_name_says_the_whole_name_and_then_what_the_row_said_before() {
    let long = "m".repeat(90);
    let cut = shown(&long, 100.0, &ten_a_char);
    assert_eq!(tip_for(&cut, &long, None).as_deref(), Some(long.as_str()));
    assert_eq!(tip_for(&cut, &long, Some("Fast and cheap")).as_deref(), Some(format!("{long}\nFast and cheap").as_str()));
    let whole = shown("Sonnet 4.5", 100.0, &ten_a_char);
    assert_eq!(tip_for(&whole, "Sonnet 4.5", None), None, "a name that is whole needs no tooltip");
    assert_eq!(tip_for(&whole, "Sonnet 4.5", Some("Fast and cheap")).as_deref(), Some("Fast and cheap"), "and the row's own is as it was");
}

/// b886: Claude Code names its default model `Default (recommended)`. A row that has room for the name says it as the agent does, and a narrow row cuts it with
/// the ellipsis, its tooltip saying the whole name: the name is never changed to `Default` where it fits.
#[test]
fn the_default_model_of_claude_code_is_named_as_the_agent_names_it_where_the_row_has_room() {
    let name = "Default (recommended)";
    let roomy = shown(name, 220.0, &ten_a_char);
    assert_eq!((roomy.text.as_str(), roomy.whole), (name, true));
    let narrow = shown(name, 100.0, &ten_a_char);
    assert_eq!((narrow.text.as_str(), narrow.whole), ("Default\u{2026}", false), "the bracket that the cut leaves at the end is not kept");
    assert_eq!(tip_for(&narrow, name, None).as_deref(), Some(name));
}
