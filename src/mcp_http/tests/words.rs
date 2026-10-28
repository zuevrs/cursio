//! What a person reads when the address of the tools cannot be opened (fix125, `w7`): the reason goes after a colon in the footer's card
//! (`Cursio could not open an address to give its tools to dsh: REASON.`), so each is a clause of plain words, in lower case, with no full stop,
//! never the system's own text with its number and never the code's words for the thing (`door`, `HTTP`). The computer is made to refuse
//! (`refused_for_this_test`): on one that works none of the three happens, and the words could not be read otherwise.

use super::super::{Limits, Refusal, Wish, open, open_with, refused_for_this_test};
use super::kit::{Recorder, door};

fn wish() -> Wish {
    Wish { args: vec!["--panes".to_string()], pane: None, asker: None }
}

/// What opening a door says while the computer refuses `refusal`; it must not open.
fn said_when_refused(refusal: Refusal) -> String {
    let _refused = refused_for_this_test(refusal);
    let opened = match refusal {
        Refusal::Program => open(wish()),
        _ => open_with(wish(), Box::new(Recorder::new()), Limits::default()),
    };
    match opened {
        Ok(_) => panic!("{refusal:?}: the door opened while the computer refused it"),
        Err(words) => words,
    }
}

/// Words that go after a colon and that a person can read: a clause, not a sentence of the system's.
fn reads_after_a_colon(words: &str) {
    assert!(words.chars().next().is_some_and(char::is_lowercase), "a clause starts in lower case: {words}");
    assert!(!words.ends_with('.'), "the card puts the full stop after it: {words}");
    for not_a_person_s in ["os error", "Os {", "kind:", "No such file", "Permission denied", "door", "HTTP", "http", "key"] {
        assert!(!words.contains(not_a_person_s), "`{not_a_person_s}` is the system's or the code's word, not a person's: {words}");
    }
}

#[test]
fn a_port_that_the_system_refuses_is_told_in_words_and_not_in_the_systems() {
    let said = said_when_refused(Refusal::Port);
    assert_eq!(said, "permission was denied");
    reads_after_a_colon(&said);
}

#[test]
fn random_numbers_that_the_system_does_not_give_are_told_for_what_they_were_for() {
    let said = said_when_refused(Refusal::RandomNumbers);
    // fix125: the key is the code's word and the door stays shut is the code's picture: a person reads of an address that is kept private.
    assert_eq!(said, "this computer gave no random numbers to keep the address private");
    reads_after_a_colon(&said);
}

#[test]
fn a_program_that_cannot_be_found_is_told_by_io_words() {
    let said = said_when_refused(Refusal::Program);
    assert_eq!(said, "cannot find its own program file: it is not there");
    assert!(!said.contains("where is cursio"), "{said}");
    reads_after_a_colon(&said);
}

#[test]
fn a_refusal_ends_with_the_test_that_asked_for_it() {
    {
        let _refused = refused_for_this_test(Refusal::Port);
        assert!(open_with(wish(), Box::new(Recorder::new()), Limits::default()).is_err());
    }
    // The guard is gone: the same call opens, where this place lets a program listen (the kit says SKIPPED where it does not).
    if let Some((door, _)) = door(wish()) {
        door.close();
    }
}
