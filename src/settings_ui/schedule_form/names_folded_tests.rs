//! The form of an automation refuses the name that the reader of the config takes for another one's (`fold::lower` of its one word): a letter written as one character and the same letter written as
//! a letter and its mark are one letter, and so are `İ` and `i`. What the form let through was left out of the list when the file was read.

use super::*;

#[test]
fn a_name_that_is_another_automations_with_a_letter_written_the_other_way_is_refused() {
    for (first, again) in [("Caf\u{e9}", "Cafe\u{301}"), ("istanbul", "\u{130}stanbul")] {
        let draft = Draft { name: again.into(), starts: Starts::Command, command: "make".into(), ..Draft::blank() };
        assert_eq!(draft.problem(&[first.to_string()]), Some(format!("An automation called {again} is there already")), "{first:?}, then {again:?}");
    }
}
