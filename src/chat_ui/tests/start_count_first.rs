//! A start whose card says that its first start is long (`VendorSpec::initialize_within_secs`: dsh and Hermes Agent, about a minute) shows its line and counts its seconds from the FIRST second, so that a person
//! who will wait that long sees from the beginning that it goes on; every other card keeps the six quiet seconds that his A998d asked for (b5701). The drawing is `window_tests/start_table.rs`'s.

use crate::chat::{ChatLog, Event};
use crate::chat_ui::cards::{COUNT_FROM, LONG_COUNT_FROM, count_from_of, next_look_from, starting_words_for, starting_words_from};
use crate::chat_ui::live_line::{Facts, Live, START_AFTER, start_facts, start_is_counted};
use crate::elapsed::took_secs;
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

/// What the line shows of its time at `at` after the first frame: nothing where the line has not come, else the time that it carries (none, or the seconds).
fn time_at(live: &mut Live, facts: &Facts, base: Instant, at: Duration) -> Option<Option<String>> {
    live.lay(Some(facts), base + at, false).line.map(|shown| shown.line.time)
}

#[test]
fn the_line_of_a_long_start_counts_its_seconds_from_the_moment_it_comes_as_a_turns_time_is_told() {
    // A person who switches to Hermes Agent with the rows of the old Thread above sees this line, not the card of an empty Thread that counts its own seconds: a minute with no count looks like a standstill.
    let base = Instant::now();
    for who in ["dsh", "Hermes Agent"] {
        let (facts, mut live) = (start_of(who), Live::default());
        assert!(facts.start_counts, "{who}: its card names a long first start and its line says the plain start");
        assert_eq!(time_at(&mut live, &facts, base, Duration::ZERO), None, "{who}: the start has just begun");
        assert_eq!(time_at(&mut live, &facts, base, ms(999)), None, "{who}: nothing under a second");
        assert_eq!(time_at(&mut live, &facts, base, ms(1000)), Some(Some(took_secs(1u64))), "{who}: the count comes with the line, at the first second");
        assert_eq!(time_at(&mut live, &facts, base, ms(12_400)), Some(Some(took_secs(12u64))), "{who}: and goes on by the second");
        assert_eq!(time_at(&mut live, &facts, base, Duration::from_secs(46)), Some(Some(took_secs(46u64))), "{who}: through the 35 to 46 s of a Hermes start that waits for its background service");
        assert_eq!(time_at(&mut live, &facts, base, Duration::from_secs(151)), Some(Some(took_secs(151u64))), "{who}: and through the minutes of a first start in a new home");
    }
}

#[test]
fn the_count_is_of_the_start_and_not_of_the_first_frame_of_a_thread_that_opened_late() {
    // A tab that was not in front when the start began is drawn for the first time 20 s in: the line comes at once and says 20 s, as the card of an empty Thread does.
    let base = Instant::now();
    let facts = start_of("Hermes Agent").began_ago(Duration::from_secs(20));
    let shown = Live::default().lay(Some(&facts), base, false).line.expect("a start that is 20 s old has its line in the first frame");
    assert_eq!(shown.line.time, Some(took_secs(20u64)));
    assert!(shown.line.rest.contains("waiting for its background service to start"), "the words of what it waits for and the count are in one line: {:?}", shown.line.rest);
}

#[test]
fn the_line_of_another_start_has_no_time_as_it_never_had() {
    let base = Instant::now();
    for who in ["Claude Code", "omp", "Codex", "Devin", VendorId::Antigravity.spec().display_name, "A program that is nobody's card"] {
        let (facts, mut live) = (start_of(who), Live::default());
        assert!(!facts.start_counts, "{who}");
        live.lay(Some(&facts), base, false);
        assert_eq!(time_at(&mut live, &facts, base, Duration::from_secs(40)), Some(None), "{who}: its line is there and its words are its own; the seconds belong to a long start");
    }
}

#[test]
fn the_install_of_an_adapter_and_a_run_of_pictures_are_given_no_count_of_this_kind() {
    // The install counts its own seconds in its words; a picture that is taken must be the same whenever the script looks.
    let mut installing = ChatLog::default();
    installing.apply(Event::Reset);
    installing.apply(Event::Hello { who: "Hermes Agent".into(), cwd: "/w".into(), ready: false, session: None });
    installing.apply(Event::Preparing { who: "Hermes Agent".into(), secs: 12 });
    let facts = start_facts(&installing, false, false, None).expect("a start");
    assert!(!facts.start_counts, "the adapter's install has its own count");
    assert_eq!(facts.began_ago(Duration::from_secs(30)).start_time(Duration::from_secs(30)), None);

    let mut steady = start_of("dsh");
    steady.steady = true;
    assert_eq!(steady.start_time(Duration::from_secs(30)), None, "a run of pictures counts nothing");
    let line = Live::default().lay(Some(&steady), Instant::now(), false).line.expect("a run of pictures has the line from its first frame");
    assert_eq!(line.line.time, None);
}

#[test]
fn the_beat_counts_a_start_only_for_a_card_that_names_a_long_one_and_only_while_it_is_on_its_way_up() {
    let up = |who: &str| Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
    for (who, counted) in [("dsh", true), ("Hermes Agent", true), ("Claude Code", false), ("omp", false)] {
        let mut log = ChatLog::default();
        log.apply(Event::Reset);
        log.apply(Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None });
        assert_eq!(start_is_counted(&log, None), counted, "{who}: on its way up");
        log.apply(up(who));
        assert!(!start_is_counted(&log, None), "{who}: up, nothing is counted any more");
    }
}
