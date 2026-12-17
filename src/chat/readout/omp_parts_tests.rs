//! What the readout keeps of what omp's context is made of. omp says its totals with every turn and what its context is made of only when it is asked (`/context`), so a Thread of omp has the totals alone
//! until a report comes: the report belongs to the omp session that was asked and to no other, is older once a turn has begun, goes with a compaction, with the agent and with the session, and a report that was
//! made before the one held changes nothing. The same rules as for Claude Code's in `parts_tests`, read here with omp's own report and its own basis.

use super::{Readout, hold};
use crate::chat::parts::{Basis, Category, Fresh, Known, Measure, Scope, Snapshot, Source};
use crate::chat::{Event, Usage};

fn hello(who: &str, session: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(session.into()) }
}

fn totals(used: u64, size: u64) -> Event {
    Event::Usage { used, size, cost: None }
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn part(id: &str, name: &str, tokens: u64) -> Category {
    Category { id: id.into(), name: name.into(), tokens: Some(tokens), measure: Measure::Estimated, items: Vec::new() }
}

/// The report that omp gave for the session `session` at the moment `at`: its own slice (`System context`) among the parts every agent has.
fn report(session: &str, at: u64) -> Snapshot {
    Snapshot {
        at,
        basis: Basis { who: Some("omp".into()), session: Some(session.into()), model: None },
        source: Source::OmpContext,
        scope: Scope::Window,
        window: Some(1_048_576),
        total: None,
        free: Some(1_000_000),
        buffer: None,
        categories: vec![
            part(Known::SYSTEM_PROMPT, "System prompt", 4_500),
            part(Known::TOOLS, "System tools", 9_800),
            part("x-system-context", "System context", 1_200),
            part(Known::CONVERSATION, "Messages", 27_300),
        ],
        partial: false,
    }
}

fn told(snapshot: Snapshot) -> Event {
    Event::ContextParts { parts: snapshot, older: false }
}

/// A readout of an omp session `o-1` that has said its totals and has not been asked for more.
fn totals_only() -> Readout {
    let mut readout = Readout::default();
    readout.watch(&hello("omp", "o-1"));
    readout.watch(&totals(14_500, 1_048_576));
    readout
}

#[test]
fn omp_that_has_said_its_totals_and_nothing_more_has_the_totals_and_no_parts() {
    let readout = totals_only();
    assert!(readout.parts().is_none(), "nothing is made up of what was not said");
    assert!(readout.told_parts().is_none(), "a window that comes later is told nothing of the parts either");
    let usage = readout.shown().expect("the totals are the reading");
    assert_eq!((usage.used, usage.size), (14_500, 1_048_576), "the totals that omp said are kept as they were said");
}

#[test]
fn the_report_of_the_session_that_was_asked_is_held_and_the_totals_are_not_moved_by_it() {
    let mut readout = totals_only();
    let before = readout.shown().cloned();
    assert!(readout.watch(&told(report("o-1", 100))), "a report for this session is news");
    let held = readout.parts().expect("held");
    assert_eq!((held.fresh, held.snapshot.at, held.snapshot.categories.len()), (Fresh::Current, 100, 4));
    assert_eq!(readout.shown().cloned(), before, "what the ring says is what omp said of its totals, whatever the report adds up to");
}

#[test]
fn a_report_of_another_omp_session_is_not_this_ones_and_changes_nothing() {
    let mut readout = totals_only();
    readout.watch(&told(report("o-1", 100)));
    let held = readout.parts().cloned();
    assert!(!readout.watch(&told(report("o-2", 200))), "another session was asked, not this one");
    assert_eq!(readout.parts().cloned(), held);
    let mut other = report("o-1", 300);
    other.basis.who = Some("Claude Code".into());
    assert!(!readout.watch(&told(other)), "a report that another agent made is not omp's");
    assert_eq!(readout.parts().cloned(), held);
}

#[test]
fn a_report_that_was_made_before_the_one_held_is_late_and_a_newer_one_replaces_it() {
    let mut readout = totals_only();
    readout.watch(&told(report("o-1", 200)));
    assert!(!readout.watch(&told(report("o-1", 100))));
    assert_eq!(readout.parts().map(|held| held.snapshot.at), Some(200));
    assert!(readout.watch(&told(report("o-1", 300))));
    assert_eq!(readout.parts().map(|held| held.snapshot.at), Some(300));
}

#[test]
fn a_message_of_the_person_makes_the_report_older_and_the_next_one_current_again() {
    let mut readout = totals_only();
    readout.watch(&told(report("o-1", 100)));
    readout.watch(&user("one more"));
    assert_eq!(readout.parts().map(|held| held.fresh), Some(Fresh::Older), "the context has moved on since it was asked");
    readout.watch(&told(report("o-1", 200)));
    assert_eq!(readout.parts().map(|held| (held.fresh, held.snapshot.at)), Some((Fresh::Current, 200)));
}

#[test]
fn a_compaction_takes_the_report_away_and_a_new_session_or_agent_leaves_none() {
    let mut readout = totals_only();
    readout.watch(&told(report("o-1", 100)));
    readout.watch(&Event::Working { doing: Some("Compacting context\u{2026}".into()), secs: 0 });
    assert_eq!(readout.parts().map(|held| held.fresh), Some(Fresh::Older), "while it runs");
    readout.watch(&Event::Note { text: "Context compacted".into(), bad: false });
    assert!(readout.parts().is_none(), "what was said of a context that is summed up is of one that is not there any more");

    let mut session = totals_only();
    session.watch(&told(report("o-1", 100)));
    session.watch(&hello("omp", "o-2"));
    assert!(session.parts().is_none(), "a session that begins has not been asked");

    let mut agent = totals_only();
    agent.watch(&told(report("o-1", 100)));
    agent.watch(&hello("Claude Code", "o-1"));
    assert!(agent.parts().is_none(), "the agent that is switched to did not say it");
    assert!(agent.told_parts().is_none());
}

#[test]
fn a_later_window_is_told_the_report_and_how_old_it_is() {
    let mut readout = totals_only();
    readout.watch(&told(report("o-1", 100)));
    readout.watch(&user("one more"));
    let older = readout.told_parts().expect("held");
    let mut late = Readout::default();
    late.watch(&hello("omp", "o-1"));
    late.watch(&older);
    assert_eq!(late.parts().map(|held| held.fresh), Some(Fresh::Older), "the window that came later has the same idea of how old it is");
}

#[test]
fn the_totals_of_the_ring_hold_through_a_report_and_a_turn_that_says_less() {
    // A turn that begins says a count of nothing before it has one: the reading holds what it had (`hold`), and the report is not what the ring says.
    let held = Usage { used: 14_500, size: 1_048_576, cost: None };
    let (said, _) = hold(Some(&held), Default::default(), &Usage { used: 0, size: 1_048_576, cost: None }, Default::default());
    assert_eq!(said.map(|usage| usage.used), Some(14_500));
}
