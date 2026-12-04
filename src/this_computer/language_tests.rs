//! The name of the computer that the window is on, in the language of the window (`i18n_other_c`, his A1033): the word of the system is made first (`os_words::system_words`: a Mac's in a
//! test of the window, a PC's on Windows) and the table is asked for that word, so a Mac and a PC each have a row of their own for it. With Russian forced the test
//! reads the real `i18n/ru.tsv`.

use super::*;
use crate::i18n::{self, Lang};
use crate::keymap::windows::as_a_pc;

#[test]
fn this_computer_is_the_word_of_the_system_and_a_russian_window_asks_the_table_for_it() {
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!((in_a_list(), in_a_sentence()), ("This Mac", "this Mac"));

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!((in_a_list(), in_a_sentence()), ("Этот Mac", "этот Mac"));
}

/// The notices that say whose a thing is, or who has no session, through the one word for this computer: the text of each, and whether the word stands at the head of it (`in_a_list`)
/// or inside it (`in_a_sentence`).
const NOTICES: [(&str, bool); 4] = [
    ("The folders to go to are {}'s: a window of another computer lists none.", false),
    ("The recent paths are {}'s: a window of another computer lists none.", false),
    ("The recent folders are {}'s: a window of another computer lists none.", false),
    ("{} has no session with that number, so nothing was opened.", true),
];

#[test]
fn a_pc_says_this_computer_in_russian_and_the_notices_that_hold_the_word_are_russian_through_for_a_mac_and_a_pc() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let mac = (in_a_list(), in_a_sentence());
    let pc = as_a_pc(|| (in_a_list(), in_a_sentence()));
    // The word of a PC has its rows, as a Mac's has: not the English of the code, and not the Mac's word.
    assert_ne!(pc, ("This PC", "this PC"), "the words for a PC have a Russian row");
    assert_ne!(pc, mac, "and a PC is no Mac in Russian either");

    // The four notices have a row each, with the one hole that the English has, filled with the word as it is said: a row is written around the word so that the line reads right with it
    // as it stands. What is read is that nothing of the English is left in the line, but for the name `Mac`.
    for (key, at_the_head) in NOTICES {
        assert_ne!(i18n::text(key), key, "{key}: the notice has a Russian row");
        for (which, words) in [("a Mac", mac), ("a PC", pc)] {
            let word = if at_the_head { words.0 } else { words.1 };
            let said = i18n::told(key, &[&word], &[]);
            let english: String = said.chars().filter(char::is_ascii_alphabetic).collect();
            assert!(english.is_empty() || english == "Mac", "{key} on {which}: the line is Russian through, with the word of the computer in it: {said}");
        }
    }
}
