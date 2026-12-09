//! What a start whose card calls it long says under its count (`long_start_card`, `first_start_words`): the card of Hermes Agent is the one that names a first start that takes long (its launcher syncs a new data
//! root before it answers), the words are made from the card's own number of seconds, and no agent whose card says nothing of it is told it takes about a minute. The drawing of the line and
//! its clock are `window_tests/silent_start.rs`'s.

use super::*;
use gpui_kit::TestAppContext;

/// What the card of the Thread's agent says under the count of a start that goes on, when the card calls its start long: the card's own reason, or the words of a first start.
fn long_start_words(who: &str, command: Option<&str>) -> Option<String> {
    long_start_card(who, command).and_then(|card| long_start_line(card, || true))
}

#[test]
fn the_card_that_names_a_long_first_start_says_so_in_minutes_made_from_its_own_number() {
    let hermes = crate::vendors::VendorId::Hermes.spec();
    assert!(hermes.initialize_within_secs.is_some(), "the card of Hermes Agent names a first start that takes long");
    assert_eq!(long_start_card(hermes.display_name, None).map(|card| first_start_words(card.typical_start_secs)).as_deref(), Some("The first start takes about a minute."));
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
    for id in crate::testkit::vendors::all() {
        let spec = id.spec();
        let words = long_start_words(spec.display_name, None);
        // Mended to the new fact: Antigravity's card gives a start that MAY be slow a longer wait (`initialize_within_secs`) and keeps the common typical start, so it has no words of a long first start; they are for the cards that name one as the usual (`names_a_long_start`).
        assert_eq!(words.is_some(), names_a_long_start(spec), "{}: the line is there where the card names a long start and nowhere else", spec.display_name);
    }
    let antigravity = crate::vendors::VendorId::Antigravity.spec();
    assert!(antigravity.initialize_within_secs.is_some() && long_start_words(antigravity.display_name, None).is_none(), "a start that may be slow is given its wait, and no word that it takes a minute");
    assert_eq!(long_start_words("", None), None, "an agent that is not known by name or by program has no card to say it");
    assert_eq!(long_start_words("Some other agent", None), None);
}

#[test]
fn the_card_is_found_by_the_agents_own_program_as_the_silent_line_finds_it() {
    let hermes = crate::vendors::VendorId::Hermes.spec();
    let command = format!("\"$CURSIO_BIN\" acp --name \"A name of the person's own\" -- {}", hermes.binaries[0]);
    assert_eq!(long_start_words("A name of the person's own", Some(&command)).as_deref(), hermes.acp_quirks.slow_start_reason());
}

/// Mended to the new fact: the card of Hermes Agent says why ITS start is long (its own background gateway, which every start has to wait for when none runs), so every Thread of it says that, and not only the first
/// of a run; the words of a first start stay for a card that names a long start and has no reason of its own, and are said by the first Thread alone.
#[test]
fn a_card_that_knows_why_its_start_is_long_says_it_in_every_thread_and_one_that_does_not_leaves_the_first_start_to_the_first() {
    let hermes = crate::vendors::VendorId::Hermes.spec();
    let reason = hermes.acp_quirks.slow_start_reason().expect("the card of Hermes Agent knows why its start is long");
    assert_eq!(long_start_line(hermes, || panic!("a card with a reason asks nobody who was first")).as_deref(), Some(reason));
    let other = crate::vendors::VendorId::Claude.spec();
    assert_eq!(other.acp_quirks.slow_start_reason(), None);
    assert_eq!(long_start_line(other, || true), Some(first_start_words(other.typical_start_secs)), "the first Thread of a card with no reason says a first start");
    assert_eq!(long_start_line(other, || false), None, "and a later one has the count alone");
}

/// The words say what a FIRST start is, so they are said once: the first Thread of an agent that waits as long as the count says has them, for as long as its start goes on, and no Thread of the same agent
/// after it does (b4958). Another agent has its own first.
#[gpui_kit::test]
fn the_long_first_start_is_said_by_the_first_thread_of_an_agent_and_by_no_other(cx: &mut TestAppContext) {
    let (first, second) = (cx.new(|_| ()).entity_id(), cx.new(|_| ()).entity_id());
    cx.update(|cx| {
        assert!(says_long_first_start("hermes", first, cx), "the first Thread to ask says it");
        assert!(says_long_first_start("hermes", first, cx), "and says it again as the frames of its start follow one another");
        assert!(!says_long_first_start("hermes", second, cx), "a second Thread of the same agent has the count alone");
        assert!(!says_long_first_start("hermes", second, cx), "however often it asks");
        assert!(says_long_first_start("another", second, cx), "an agent of its own has its own first");
    });
}
