//! What a start whose card calls it long says under its count (`long_start_words`): the card of Hermes Agent is the one that names a first start that takes long (its launcher syncs a new data
//! root before it answers), the words are made from the card's own number of seconds, and no agent whose card says nothing of it is told it takes about a minute. The drawing of the line and
//! its clock are `window_tests/silent_start.rs`'s.

use super::*;

#[test]
fn the_card_that_names_a_long_first_start_says_so_in_minutes_made_from_its_own_number() {
    let hermes = crate::vendors::VendorId::Hermes.spec();
    assert!(hermes.initialize_within_secs.is_some(), "the card of Hermes Agent names a first start that takes long");
    assert_eq!(long_start_words(hermes.display_name, None).as_deref(), Some("The first start takes about a minute."));
    // The words come from the card's number of seconds, rounded to whole minutes, a minute is said as `a minute` and more of them as the window says a time (`2m`).
    assert_eq!(first_start_words(0), "The first start takes about a minute.");
    assert_eq!(first_start_words(hermes.typical_start_secs), "The first start takes about a minute.");
    assert_eq!(first_start_words(89), "The first start takes about a minute.");
    assert_eq!(first_start_words(90), "The first start takes about 2m.");
    assert_eq!(first_start_words(300), "The first start takes about 5m.");
    assert_eq!(first_start_words(u64::MAX), first_start_words(u64::MAX - 1), "a number past the end of the counts is no panic");
}

#[test]
fn an_agent_whose_card_says_nothing_of_a_long_first_start_is_told_nothing() {
    for id in crate::vendors::all() {
        let spec = id.spec();
        let words = long_start_words(spec.display_name, None);
        assert_eq!(words.is_some(), spec.initialize_within_secs.is_some(), "{}: the line is there where the card names a long start and nowhere else", spec.display_name);
    }
    assert_eq!(long_start_words("", None), None, "an agent that is not known by name or by program has no card to say it");
    assert_eq!(long_start_words("Some other agent", None), None);
}

#[test]
fn the_card_is_found_by_the_agents_own_program_as_the_silent_line_finds_it() {
    let hermes = crate::vendors::VendorId::Hermes.spec();
    let command = format!("\"$CURSIO_BIN\" acp --name \"A name of the person's own\" -- {}", hermes.binaries[0]);
    assert_eq!(long_start_words("A name of the person's own", Some(&command)).as_deref(), Some("The first start takes about a minute."));
}
