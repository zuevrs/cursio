//! What the list of tabs at the side does with the name of a section that is typed in other letters than the one it has (the audit `night_text_folding_and_unicode_search`): the list does not tell
//! `Review` from `review`, and does not tell a name from the same letters written another way (a letter and its mark apart, the dotted capital `İ` and the `i` of a keyboard) either.

use super::*;

#[test]
fn the_list_does_not_tell_a_name_from_the_same_letters_written_the_other_way() {
    for (first, second) in [
        ("Caf\u{e9}", "cafe\u{301}"),
        ("Cafe\u{301}", "caf\u{e9}"),
        ("\u{130}stanbul", "istanbul"),
        ("istanbul", "\u{130}STANBUL"),
        ("\u{419}\u{43e}\u{434}", "\u{438}\u{306}\u{43e}\u{434}"),
        ("\u{3bf}\u{3b4}\u{3bf}\u{3c2}", "\u{39f}\u{394}\u{39f}\u{3a3}"),
    ] {
        let mut memory = ListMemory::default();
        assert_eq!(memory.add(first), Some(first.to_string()), "{first:?}");
        assert_eq!(memory.add(second), None, "{second:?} is the section {first:?}");
        assert_eq!(memory.named(second), Some(first), "{second:?} names {first:?}");
        assert_eq!(memory.names(), [first], "one section, not two that read alike");
    }
}

#[test]
fn a_fresh_name_is_not_one_that_a_section_has_in_other_letters() {
    let mut memory = ListMemory::default();
    assert!(memory.add("Caf\u{e9}").is_some());
    assert_eq!(memory.fresh_name("cafe\u{301}"), "cafe\u{301} 2");
}

#[test]
fn the_list_tells_names_apart_that_are_not_the_same_letters() {
    let mut memory = ListMemory::default();
    assert!(memory.add("Cafe").is_some());
    assert!(memory.add("Caf\u{e9}").is_some(), "a mark makes another letter");
    assert!(memory.add("\u{415}\u{43b}\u{43a}\u{430}").is_some());
    assert!(memory.add("\u{401}\u{43b}\u{43a}\u{430}").is_some(), "`ё` is not `е`");
    assert_eq!(memory.names().len(), 4);
}
