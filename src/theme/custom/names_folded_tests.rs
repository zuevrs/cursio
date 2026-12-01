use super::edit::{Draft, first_name_over, same_name};
use super::save::id_of;

/// One name each way: a letter that is one character or a letter and the mark put on it (`é`, `й`), and a capital `İ` that the fold reads as `i`.
const ALIKE: [(&str, &str); 3] = [("Caf\u{e9}", "Cafe\u{301}"), ("Istanbul", "\u{130}stanbul"), ("\u{419}ога", "\u{418}\u{306}ога")];

#[test]
fn two_names_with_a_letter_written_the_other_way_are_one_name() {
    for (one, other) in ALIKE {
        assert!(same_name(one, other), "{one:?} and {other:?} read alike");
        assert!(same_name(other, one), "{other:?} and {one:?} read alike");
    }
}

#[test]
fn a_new_look_is_numbered_when_a_look_has_its_name_written_the_other_way() {
    let taken = vec![("a".to_string(), "My Caf\u{e9}".to_string())];
    assert_eq!(first_name_over("Cafe\u{301}", &taken), "My Cafe\u{301} 2");
}

#[test]
fn a_look_may_not_take_the_name_of_another_with_a_letter_written_the_other_way() {
    let base = *crate::theme::schemes::find("nord").expect("Nord is built in");
    for (one, other) in ALIKE {
        let others = vec![("other".to_string(), one.to_string())];
        let mut draft = Draft::new(&base, false, &[]);
        draft.set_name(other);
        assert_eq!(draft.name_trouble(&others), Some(format!("There is already a scheme called {one}")), "{other:?} against {one:?}");
    }
}

#[test]
fn a_name_in_another_alphabet_is_one_id_whichever_way_its_letters_are_written() {
    let (one, other) = ("\u{419}ога", "\u{418}\u{306}ога");
    assert!(id_of(one).starts_with("look-"), "the premise: no letter of the name is one that an id keeps");
    assert_eq!(id_of(one), id_of(other));
}
