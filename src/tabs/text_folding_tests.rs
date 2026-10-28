//! What the strip of tabs does with a name that takes more or less room than its count of `char`s: the label of a project is as wide as the cells of
//! its name (a han takes two, a mark that goes on its letter none), and a name that has a word in it which is not for the eye between two blanks has
//! one blank there and not two. A name in Russian is one cell for each letter, so for the owner nothing moves.
use super::*;

#[test]
fn the_label_of_a_project_is_as_wide_as_the_cells_of_its_name() {
    let (_, six_cells) = label_of("abcdef");
    assert_eq!(label_of("\u{65e5}\u{672c}\u{8a9e}").1, six_cells, "three han are six cells");
    assert_eq!(label_of("\u{1112}\u{1161}\u{11ab}\u{1100}\u{116e}\u{11a8}\u{110b}\u{1165}").1, six_cells, "the jamo of three syllables are the six cells that the syllables are");
    assert_eq!(label_of("e\u{301}\u{323}\u{302}x").1, label_of("ex").1, "marks that go on a letter take no room");
    assert_eq!(label_of("\u{436}\u{438}\u{440}\u{430}\u{444}").1, label_of("abcde").1, "a Russian letter is one cell");
}

#[test]
fn a_word_that_is_not_for_the_eye_between_two_blanks_leaves_one_blank() {
    assert_eq!(clean_name("one \u{200b} two").as_deref(), Some("one two"));
    assert_eq!(clean_name("one \u{202e}\u{200b} two").as_deref(), Some("one two"));
    assert_eq!(clean_name("he\u{200b}llo").as_deref(), Some("hello"));
    assert_eq!(clean_name(" \u{200b}\u{feff} "), None);
}
