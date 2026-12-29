//! What the readout keeps of the parts of the context when the totals say something after them, whatever they say. The totals (`Usage`) and the parts (`ContextParts`) are two readings that two paths
//! bring, and one is no word on the other: a total that is more, less than the parts add up to, nothing, or in another window does not take the parts away or make them older. What does is a turn that
//! begins (a message of the person, one that waited, a report of a helper), a compaction, a session, an agent or a model that is another, and a snapshot that is newer (`parts_tests`, `omp_parts_tests`).

use super::Readout;
use crate::chat::Event;
use crate::chat::parts::{Basis, Category, Fresh, Known, Measure, Scope, Snapshot, Source};
use std::sync::Arc;

fn hello(session: &str) -> Event {
    Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some(session.into()) }
}

fn totals(used: u64, size: u64) -> Event {
    Event::Usage { used, size, cost: None }
}

/// What an agent gave of a context of 40,200 tokens in a window of 200,000 for the session `session`, at the moment `at`.
fn breakdown(session: &str, at: u64) -> Snapshot {
    let part = |id: &str, name: &str, tokens: u64| Category { id: id.into(), name: name.into(), tokens: Some(tokens), measure: Measure::Estimated, items: Vec::new() };
    Snapshot {
        at,
        basis: Basis { who: Some("omp".into()), session: Some(session.into()), model: None },
        source: Source::OmpContext,
        scope: Scope::Window,
        window: Some(200_000),
        total: Some(40_200),
        free: Some(129_800),
        buffer: Some(30_000),
        categories: vec![part(Known::SYSTEM_PROMPT, "System prompt", 6_200), part(Known::TOOLS, "System tools", 12_400), part(Known::CONVERSATION, "Messages", 21_600)],
        partial: false,
    }
}

fn given(session: &str, at: u64) -> Event {
    Event::ContextParts { parts: breakdown(session, at), older: false }
}

#[test]
fn totals_that_come_after_a_breakdown_say_nothing_of_it_whatever_they_are() {
    let mut readout = Readout::default();
    readout.watch(&hello("o-1"));
    readout.watch(&totals(40_200, 200_000));
    readout.watch(&given("o-1", 100));
    let kept = readout.parts().cloned().expect("held");
    assert_eq!(kept.fresh, Fresh::Current);
    for (used, size) in [(52_000, 200_000), (9_000, 200_000), (40_200, 200_000), (0, 200_000), (40_200, 1_000_000), (0, 0)] {
        readout.watch(&totals(used, size));
        let held = readout.parts().unwrap_or_else(|| panic!("the breakdown is still held after {used} of {size}"));
        assert!(Arc::ptr_eq(&held.snapshot, &kept.snapshot), "it is the snapshot that was given, after {used} of {size}");
        assert_eq!(held.fresh, Fresh::Current, "a total is no turn: {used} of {size}");
    }
    assert_eq!(readout.told_parts(), Some(Event::ContextParts { parts: breakdown("o-1", 100), older: false }), "and a window that comes later is told the same");
}

#[test]
fn a_total_that_falls_below_what_the_parts_add_up_to_does_not_take_them_away() {
    // The ring and the breakdown are two counts, and the shape says where they disagree (`Shape::conflict`); the parts go when what they were of goes (a compaction, a clear, another session).
    let mut readout = Readout::default();
    readout.watch(&hello("o-1"));
    readout.watch(&given("o-1", 100));
    readout.watch(&totals(40_200, 200_000));
    for used in [30_000, 12_000, 12_000] {
        readout.watch(&totals(used, 200_000));
    }
    assert_eq!(readout.parts().map(|held| (held.fresh, held.snapshot.at, held.snapshot.total)), Some((Fresh::Current, 100, Some(40_200))));
}

#[test]
fn a_breakdown_that_is_given_before_the_first_totals_stays_when_they_come() {
    // An extension of omp's can say its breakdown before omp says any total.
    let mut readout = Readout::default();
    readout.watch(&hello("o-1"));
    assert!(readout.watch(&given("o-1", 100)), "it is news");
    assert!(readout.shown().is_none(), "no ring is made of a breakdown");
    readout.watch(&totals(14_500, 200_000));
    assert_eq!(readout.parts().map(|held| (held.fresh, held.snapshot.at)), Some((Fresh::Current, 100)));
    assert_eq!(readout.shown().map(|usage| usage.used), Some(14_500));
}

#[test]
fn only_a_snapshot_makes_older_parts_current_again_and_a_total_does_not() {
    let mut readout = Readout::default();
    readout.watch(&hello("o-1"));
    readout.watch(&given("o-1", 100));
    readout.watch(&Event::User { text: "one more".into(), queued: false, files: Vec::new() });
    assert_eq!(readout.parts().map(|held| held.fresh), Some(Fresh::Older));
    readout.watch(&totals(54_000, 200_000));
    assert_eq!(readout.parts().map(|held| (held.fresh, held.snapshot.at)), Some((Fresh::Older, 100)), "the total of the turn that the message began is no word on what was said before it");
    readout.watch(&given("o-1", 200));
    assert_eq!(readout.parts().map(|held| (held.fresh, held.snapshot.at)), Some((Fresh::Current, 200)));
}
