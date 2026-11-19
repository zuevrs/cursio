//! A letter typed in the Files tree or the Changes list picks the next row whose name begins with it. The first letter of a name is its first cluster, spelled as one
//! character or as a letter and its marks (a Mac gives `й` as `и` and a breve, and a disk keeps the name as it was given), so the key that types the one picks the name that
//! is spelled with the other, and the key of the letter that is only its base does not.

use super::*;

/// The row that `letter` picks from the first row of `names`.
fn pick(letter: char, names: &[&str]) -> Option<usize> {
    jump_to_letter(letter, 0, names.len(), |row| names.get(row).map(|name| (*name).to_string()))
}

#[test]
fn a_letter_picks_the_name_that_begins_with_it_whether_the_name_spells_it_as_one_character_or_as_a_letter_and_its_mark() {
    // `Йод` with `й` as one character and as `и` and a breve, and `иной`, which begins with the plain `и`.
    let (one, two, plain) = ("\u{419}\u{43e}\u{434}", "\u{418}\u{306}\u{43e}\u{434}", "\u{438}\u{43d}\u{43e}\u{439}");
    assert_eq!(pick('\u{439}', &["alpha", one]), Some(1));
    assert_eq!(pick('\u{439}', &["alpha", two]), Some(1), "the `й` of one character picks the name that spells it as two");
    assert_eq!(pick('\u{438}', &["alpha", one, plain]), Some(2));
    assert_eq!(pick('\u{438}', &["alpha", two, plain]), Some(2), "the plain `и` does not pick the name that begins with `й`");
    // A syllable of Hangul as one character and as three jamo.
    assert_eq!(pick('\u{d55c}', &["a", "\u{1112}\u{1161}\u{11ab}\u{1100}\u{116e}\u{11a8}"]), Some(1));
    // `é` as one character and as `e` and an acute: one letter, which the plain `e` picks in neither spelling.
    let acute = ["a", "\u{c9}clair", "E\u{301}clair", "eclair"];
    assert_eq!(pick('\u{e9}', &acute), Some(1));
    assert_eq!(pick('\u{e9}', &["a", "E\u{301}clair"]), Some(1));
    assert_eq!(pick('e', &acute), Some(3), "a name that begins with `é` does not begin with `e`");
}

#[test]
fn what_a_letter_picked_before_is_picked_still() {
    let names = ["apple.txt", "Banana.txt", "blueberry.txt", ".gitignore", "\u{43f}\u{43e}\u{434}\u{430}\u{440}\u{43e}\u{43a}.txt", "\u{3a3}\u{3af}\u{3c3}\u{3c5}\u{3c6}\u{3bf}\u{3c2}", "\u{130}stanbul", "\u{1c5}"];
    assert_eq!(pick('b', &names), Some(1));
    assert_eq!(pick('B', &names), Some(1), "capital and small are one letter");
    assert_eq!(pick('\u{41f}', &names), Some(4), "in any alphabet");
    assert_eq!(pick('\u{3c3}', &names), Some(5), "a capital sigma at the beginning of a name is the small one");
    assert_eq!(pick('\u{130}', &names), Some(6));
    // MENDED with b2728: the dotted capital is the `i` that it is in the one form of the searches (`fold::lower` drops the dot), so the key of the small `i` picks it, as the Turkish key of the dotted small `i` must.
    assert_eq!(pick('i', &names), Some(6), "the dotted capital is a plain i in the form that every search folds to");
    assert_eq!(pick('\u{1c6}', &names), Some(7), "a capital, a small and a title case of one letter");
    assert_eq!(pick('z', &names), None);
    assert_eq!(jump_to_letter('a', 0, 0, |_| None), None, "no rows");
    // A letter whose marks make no one character with it (Devanagari `ka` and a vowel sign) is still the key of the letter.
    assert_eq!(pick('\u{915}', &["a", "\u{915}\u{93f}.txt"]), Some(1), "the base letter picks the name that begins with it and its marks");
}
