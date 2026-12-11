//! When a helper that is at work has gone quiet: what its card holds is looked at each time the Thread is told something (`subagent_card::note_words`), and the helper's last word is the
//! last look at which it held more or other than at the look before. A call that began and ended between two looks counts, which the clocks of `Took` would miss. The tests give the
//! looks the times they want, so none of them waits.

use super::*;
use crate::chat::{Detail, Item, Tool, ToolState};
use crate::chat_tools::{SUBAGENT, Tree};
use crate::chat_ui::subagent_card::{Held, QUIET_AFTER, Spoke, held_under, note_words, quiet_of, quiet_words};
use std::collections::HashMap;
use std::time::{Duration, Instant};

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn call(id: &str, kind: &str, parent: Option<&str>, state: ToolState, printed: &[&str]) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: id.into(),
        kind: kind.into(),
        state,
        details: printed.iter().map(|line| Detail::Output((*line).into())).collect(),
        whole: Vec::new(),
        parent: parent.map(str::to_string),
        agent: None,
        args: None,
        purpose: None,
    })
}

/// A Thread of one message and a helper at work (its card is the item at 1), with the calls under it that the test gives.
fn thread(under: Vec<Item>) -> Vec<Item> {
    let mut items = vec![user(), call("h1", SUBAGENT, None, ToolState::Running, &[])];
    items.extend(under);
    items
}

fn held(items: &[Item]) -> Held {
    held_under(items, &Tree::of(items), 1)
}

/// The clocks of the calls that the window saw at work: the card is seen, with the id that a look must find again.
fn clocks(began: Instant, id: u64) -> HashMap<usize, Took> {
    HashMap::from([(1, Took::begun(id, began, false))])
}

fn look(spoke: &mut HashMap<usize, Spoke>, items: &[Item], took: &HashMap<usize, Took>, now: Instant) {
    note_words(spoke, items, &Tree::of(items), took, now);
}

#[test]
fn a_call_that_began_ended_or_printed_under_the_card_is_a_word_of_the_helper() {
    let looks = [
        thread(vec![]),
        thread(vec![call("r1", "read", Some("h1"), ToolState::Running, &[])]),
        thread(vec![call("r1", "read", Some("h1"), ToolState::Done, &[])]),
        thread(vec![call("r1", "read", Some("h1"), ToolState::Done, &["one line"])]),
        thread(vec![call("r1", "read", Some("h1"), ToolState::Done, &["one line", "and a second"])]),
        thread(vec![call("r1", "read", Some("h1"), ToolState::Done, &["one line", "and a second"]), call("r2", "read", Some("h1"), ToolState::Running, &[])]),
    ];
    for pair in looks.windows(2) {
        assert_ne!(held(&pair[0]), held(&pair[1]), "each look holds more than the one before: {pair:?}");
    }
    assert_eq!(held(&looks[3]), held(&looks[3].clone()), "the same Thread is the same to look at");
}

#[test]
fn a_line_that_goes_on_is_a_word_though_the_number_of_lines_is_the_same() {
    let short = thread(vec![call("r1", "read", Some("h1"), ToolState::Running, &["the first words"])]);
    let longer = thread(vec![call("r1", "read", Some("h1"), ToolState::Running, &["the first words, and then the rest of them"])]);
    assert_ne!(held(&short), held(&longer));
}

#[test]
fn what_a_helper_of_the_helper_does_is_a_word_of_the_helper_too() {
    let before = thread(vec![call("g1", SUBAGENT, Some("h1"), ToolState::Running, &[])]);
    let after = thread(vec![call("g1", SUBAGENT, Some("h1"), ToolState::Running, &[]), call("r1", "read", Some("g1"), ToolState::Running, &[])]);
    assert_ne!(held(&before), held(&after), "a call two levels down is under the card");
}

#[test]
fn the_last_word_stays_where_it_was_until_the_card_holds_something_else() {
    let start = Instant::now();
    let took = clocks(start, 7);
    let mut spoke = HashMap::new();
    let busy = thread(vec![call("r1", "read", Some("h1"), ToolState::Running, &[])]);
    look(&mut spoke, &busy, &took, start);
    assert_eq!(spoke[&1].at, start, "the first look finds the helper as it stands, and counts from there");
    look(&mut spoke, &busy, &took, start + secs(300));
    look(&mut spoke, &busy, &took, start + secs(599));
    assert_eq!(spoke[&1].at, start, "looks that find the same card say nothing new");
    let printed = thread(vec![call("r1", "read", Some("h1"), ToolState::Running, &["a line"])]);
    look(&mut spoke, &printed, &took, start + secs(700));
    assert_eq!(spoke[&1].at, start + secs(700), "a line printed is the helper speaking, at the look that found it");
}

#[test]
fn a_helper_is_quiet_from_ten_minutes_without_a_word_on_and_not_before() {
    let start = Instant::now();
    let took = clocks(start, 7);
    let mut spoke = HashMap::new();
    look(&mut spoke, &thread(vec![]), &took, start);
    assert_eq!(QUIET_AFTER, secs(600), "ten minutes without a word of it");
    assert_eq!(quiet_of(&spoke[&1], start + secs(599)), None);
    assert_eq!(quiet_of(&spoke[&1], start + secs(600)), Some(secs(600)));
    assert_eq!(quiet_of(&spoke[&1], start + secs(3 * 3600)), Some(secs(3 * 3600)), "and it is as long as it has been");
    assert_eq!(quiet_of(&spoke[&1], start), None, "a clock that is behind the word makes no negative time");
}

#[test]
fn a_card_that_took_the_place_of_another_call_does_not_lend_its_silence() {
    let start = Instant::now();
    let mut spoke = HashMap::new();
    let items = thread(vec![]);
    look(&mut spoke, &items, &clocks(start, 7), start);
    // Another call is at that place now (what is told again from a session lists its rows anew): it has its own clock and its own id.
    look(&mut spoke, &items, &clocks(start + secs(900), 8), start + secs(900));
    assert_eq!(spoke[&1].at, start + secs(900), "counted from the look at which the new card was found");
    assert_eq!(spoke[&1].id, 8);
}

#[test]
fn only_the_cards_of_helpers_that_the_window_saw_at_work_are_looked_at() {
    let start = Instant::now();
    let mut spoke = HashMap::new();
    // A plain call at work has a clock, and no helper is under it.
    let plain = vec![user(), call("c1", "execute", None, ToolState::Running, &["building"])];
    look(&mut spoke, &plain, &clocks(start, 7), start);
    assert!(spoke.is_empty(), "no card of a helper, no word of it");
    // A helper that has no clock (a Thread that was taken up again) says nothing of its silence.
    look(&mut spoke, &thread(vec![]), &HashMap::new(), start);
    assert!(spoke.is_empty(), "a card that was never seen at work has no silence to count");
    // A card that left the clocks leaves the looks with them.
    look(&mut spoke, &thread(vec![]), &clocks(start, 7), start);
    assert_eq!(spoke.len(), 1);
    look(&mut spoke, &thread(vec![]), &HashMap::new(), start + secs(5));
    assert!(spoke.is_empty());
}

#[test]
fn the_notice_says_for_how_long_in_the_span_the_window_says_a_time_with() {
    let said = quiet_words(secs(11 * 60 + 5));
    assert!(said.contains(&crate::elapsed::span(11 * 60 + 5)), "{said}");
}
