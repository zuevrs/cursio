//! A start whose card says that its first start is long (`VendorSpec::initialize_within_secs`: dsh and Hermes Agent, about a minute) shows its line and counts its seconds from the FIRST second, so that a person
//! who will wait that long sees from the beginning that it goes on; every other card keeps the six quiet seconds that his A998d asked for (b5701). The drawing is `window_tests/start_table.rs`'s.

use crate::chat::{ChatLog, Event};
use crate::chat_ui::cards::{COUNT_FROM, LONG_COUNT_FROM, count_from_of, next_look_from, starting_words_for, starting_words_from};
use crate::chat_ui::live_line::{Facts, Live, START_AFTER, start_facts};
use crate::vendors::VendorId;
use std::time::{Duration, Instant};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The facts of a start of the agent that calls itself `who`, as the Thread of that agent has them while it comes up.
fn start_of(who: &str) -> Facts {
    let mut log = ChatLog::default();
    log.apply(Event::Reset);
    log.apply(Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None });
    start_facts(&log, false, false, None).expect("a start on its way up")
}

#[test]
fn only_the_cards_that_name_a_long_first_start_count_from_the_first_second() {
    for id in crate::testkit::vendors::all() {
        let spec = id.spec();
        // Mended to the new fact: Antigravity's card says that a start MAY be slow (`initialize_within_secs`, for its wait and its words) but its typical start is the common one, so the one second is for the cards whose start is long too.
        let long = spec.initialize_within_secs.is_some() && spec.typical_start_secs > crate::vendors::DEFAULT_TYPICAL_START_SECS;
        let expected = if long { LONG_COUNT_FROM } else { COUNT_FROM };
        assert_eq!(count_from_of(Some(spec)), expected, "{}: one second where the card names a long start, six everywhere else", spec.display_name);
    }
    assert_eq!(count_from_of(None), COUNT_FROM, "an agent with no card is a start like any other");
    let antigravity = VendorId::Antigravity.spec();
    assert!(antigravity.initialize_within_secs.is_some(), "its card names a start that may be slow");
    assert_eq!(count_from_of(Some(antigravity)), COUNT_FROM, "and its start of 1 to 4 s shows no line that comes at the first second and goes at the third");
    // The two that the owner named do name a long start; without this the loop above would pass for a list that has none.
    for id in [VendorId::Dsh, VendorId::Hermes] {
        assert!(id.spec().initialize_within_secs.is_some(), "{}: its card names a long first start", id.spec().display_name);
    }
    assert!(LONG_COUNT_FROM < COUNT_FROM);
    assert_eq!(LONG_COUNT_FROM, Duration::from_secs(1));
}

#[test]
fn the_count_comes_with_the_first_second_of_a_long_start_and_with_the_sixth_of_any_other() {
    let counted = |who: &str, waited: Duration, from: Duration| starting_words_from(who, None, waited, from) != starting_words_for(who, None);
    // A card that names a long start: nothing of time under a second, the count from it, and on from there.
    assert!(!counted("dsh", ms(999), LONG_COUNT_FROM));
    assert!(counted("dsh", ms(1000), LONG_COUNT_FROM));
    assert!(counted("dsh", Duration::from_secs(30), LONG_COUNT_FROM));
    // Any other card: not at one second, not at 5.999, yes at six.
    assert!(!counted("omp", ms(1000), COUNT_FROM));
    assert!(!counted("omp", ms(5999), COUNT_FROM));
    assert!(counted("omp", ms(6000), COUNT_FROM));
    // The first install of an adapter has its own count and none of this.
    assert_eq!(starting_words_from("pi", Some(3), Duration::from_secs(30), LONG_COUNT_FROM), starting_words_for("pi", Some(3)));
}

#[test]
fn the_first_look_asked_for_is_the_count_of_the_card_and_each_second_follows_it() {
    let after = Duration::from_secs(20);
    assert_eq!(next_look_from(Duration::ZERO, after, true, LONG_COUNT_FROM), Some(LONG_COUNT_FROM), "no frame is asked for at 6 s by a card that counts from 1 s");
    assert_eq!(next_look_from(ms(999), after, true, LONG_COUNT_FROM), Some(LONG_COUNT_FROM));
    assert_eq!(next_look_from(LONG_COUNT_FROM, after, true, LONG_COUNT_FROM), Some(Duration::from_secs(2)), "then each second");
    assert_eq!(next_look_from(Duration::ZERO, after, true, COUNT_FROM), Some(COUNT_FROM), "the common card waits for its sixth second as it did");
}

#[test]
fn the_facts_of_a_start_say_when_its_line_comes_from_its_card() {
    for who in ["dsh", "Hermes Agent"] {
        assert_eq!(start_of(who).start_after, LONG_COUNT_FROM, "{who}: its card names a long first start");
    }
    for who in ["Claude Code", "omp", "Codex", "A program that is nobody's card", ""] {
        assert_eq!(start_of(who).start_after, START_AFTER, "{who:?}: the six quiet seconds");
    }
    assert!(LONG_COUNT_FROM <= START_AFTER, "the line of a long start never comes later than the common one");
    // Facts that name no moment (built from `Default`, as the tests of the line do) have the common one and not the first second.
    assert_eq!(Facts::default().start_wait(), START_AFTER, "no moment named: the six seconds");
    assert_eq!(start_of("dsh").start_wait(), LONG_COUNT_FROM);
}

#[test]
fn the_line_of_a_long_start_comes_with_its_first_second_and_the_line_of_another_start_with_its_sixth() {
    let base = Instant::now();
    let (long, common) = (start_of("dsh"), start_of("Claude Code"));
    let (mut live, mut other) = (Live::default(), Live::default());
    assert!(live.lay(Some(&long), base, false).line.is_none(), "the start has just begun");
    assert!(live.lay(Some(&long), base + ms(999), false).line.is_none());
    assert!(live.lay(Some(&long), base + ms(1000), false).line.is_some(), "a start that takes a minute says so from the first second");
    assert!(other.lay(Some(&common), base, false).line.is_none());
    assert!(other.lay(Some(&common), base + ms(1000), false).line.is_none(), "a start like the starts of his own window says nothing yet");
    assert!(other.lay(Some(&common), base + ms(5999), false).line.is_none());
    assert!(other.lay(Some(&common), base + ms(6000), false).line.is_some());
}

#[test]
fn a_start_that_began_before_the_thread_was_looked_at_has_its_line_by_its_own_age() {
    // A Thread that opens over a start that is a second old has the line of a long start at once, and has none of a common start that is as old.
    let base = Instant::now();
    let (mut live, mut other) = (Live::default(), Live::default());
    assert!(live.lay(Some(&start_of("dsh").began_ago(ms(1500))), base, false).line.is_some());
    assert!(other.lay(Some(&start_of("Claude Code").began_ago(ms(1500))), base, false).line.is_none());
}
