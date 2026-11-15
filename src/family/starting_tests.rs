//! What the row of a helper says while its Thread is on its way up (`Event::Starting`, `Bar::event_of`): `Starting`, with what the start waits for where the Thread says it,
//! in place of `Started` or `Idle`, which told a person nothing of a start that took long. The words are plain functions of a state, so no window is opened; what the window draws
//! of them is `window_tests/family_starting.rs`'s, and what the workspace tells the bar is `workspace/family_starting_tests.rs`'s.

use super::*;
use crate::rail::Look;

fn kin(pane: u32, name: &str, look: Look, said: Option<&str>) -> Kin {
    Kin { pane, name: name.into(), look, said: said.map(str::to_string), offers: None, how: None, mark: None, held: None }
}

const GETTING_READY: &str = "Getting omp ready (first time only)\u{2026}";

#[test]
fn a_row_that_is_starting_says_so_in_a_word_and_what_it_waits_for_under_the_name() {
    assert_eq!(Event::Starting(None).words(), "Starting");
    assert_eq!(Event::Starting(Some(GETTING_READY.into())).words(), format!("Starting: {GETTING_READY}"));
    assert_eq!(Event::Starting(None).row_words(None), ("Starting".to_string(), None));
    assert_eq!(Event::Starting(Some(GETTING_READY.into())).row_words(None), ("Starting".to_string(), Some(GETTING_READY.to_string())));
    // What the pane said of itself is not put under a start: it has said nothing yet.
    assert_eq!(Event::Starting(None).row_words(Some("Reading the diff")), ("Starting".to_string(), None));
}

#[test]
fn a_row_that_is_starting_has_the_look_of_a_pane_that_is_at_work() {
    // The dot of a start is the colour that the same pane has once it works, as a row that said `Started` has it.
    assert_eq!(Event::Starting(None).look(), Look::Working);
    assert_eq!(Event::Starting(None).look(), Event::Started.look());
}

#[test]
fn a_pane_that_stands_as_nothing_and_is_starting_says_starting_whatever_the_feed_says_of_it() {
    let bar = Bar::new(vec![kin(4, "builder", Look::Idle, None), kin(5, "scout", Look::Idle, None)], None).with_starting(vec![(4, None)]);
    for latest in [None, Some(FeedKind::Started), Some(FeedKind::Ended)] {
        assert_eq!(bar.event_of(&bar.kids[0], latest), Event::Starting(None), "{latest:?}");
    }
    // The pane that is not in the list is as it was: the feed's own words.
    assert_eq!(bar.event_of(&bar.kids[1], Some(FeedKind::Started)), Event::Started);
    assert_eq!(bar.event_of(&bar.kids[1], None), Event::Idle);
}

#[test]
fn the_words_of_what_the_start_waits_for_come_with_the_pane() {
    let bar = Bar::new(vec![kin(4, "builder", Look::Idle, None)], None).with_starting(vec![(4, Some(GETTING_READY.into()))]);
    assert_eq!(bar.event_of(&bar.kids[0], None), Event::Starting(Some(GETTING_READY.into())));
}

#[test]
fn a_pane_that_asks_works_failed_or_finished_says_that_and_not_that_it_starts() {
    for (look, said, event) in [
        (Look::Waiting, Some("Run the tests?"), Event::Asking),
        (Look::Working, Some("Reading"), Event::Working(Some("Reading".into()))),
        (Look::Error, Some("Build failed"), Event::Failed(Some("Build failed".into()))),
        (Look::Done, None, Event::Finished),
    ] {
        let bar = Bar::new(vec![kin(4, "builder", look, said)], None).with_starting(vec![(4, None)]);
        assert_eq!(bar.event_of(&bar.kids[0], Some(FeedKind::Started)), event, "{look:?}");
    }
}

#[test]
fn a_bar_that_was_told_nothing_of_starts_says_what_the_row_always_said() {
    let bar = Bar::new(vec![kin(4, "builder", Look::Idle, None)], None);
    assert!(bar.starting.is_empty());
    assert_eq!(bar.event_of(&bar.kids[0], Some(FeedKind::Started)), Event::Started);
    assert_eq!(bar.event_of(&bar.kids[0], Some(FeedKind::Ended)), Event::Stopped);
    assert_eq!(Bar::default().starting, Vec::<(u32, Option<String>)>::new());
}

#[test]
fn the_row_waits_as_long_as_the_thread_s_own_line_of_the_start() {
    assert_eq!(STARTING_AFTER, std::time::Duration::from_secs(2));
}
