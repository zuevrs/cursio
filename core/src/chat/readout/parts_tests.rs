//! What the readout keeps of what the context is made of: a snapshot belongs to the session, the agent and the model that gave it, is older once a turn has begun, goes with a compaction, and is
//! not replaced by one that was made before it.

use super::Readout;
use crate::chat::parts::{Basis, Category, Fresh, Known, Measure, Scope, Snapshot, Source};
use crate::chat::{Event, Setting};

fn hello(who: &str, session: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(session.into()) }
}

fn model(name: &str) -> Event {
    Event::Settings { items: vec![Setting { id: "model".into(), name: "Model".into(), category: "model".into(), current: name.into(), choices: Vec::new(), note: String::new() }] }
}

fn user(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

/// A snapshot that Claude Code made for the session `session` at the moment `at`, with the model it had if one is said.
fn snapshot(session: &str, at: u64, model: Option<&str>) -> Snapshot {
    Snapshot {
        at,
        basis: Basis { who: Some("Claude Code".into()), session: Some(session.into()), model: model.map(str::to_string) },
        source: Source::ClaudeContext,
        scope: Scope::Window,
        window: Some(200_000),
        total: Some(40_000),
        free: Some(127_000),
        buffer: Some(33_000),
        categories: vec![Category { id: Known::TOOLS.into(), name: "System tools".into(), tokens: Some(10_000), measure: Measure::Estimated, items: Vec::new() }],
        partial: false,
    }
}

fn told(snapshot: Snapshot, older: bool) -> Event {
    Event::ContextParts { parts: snapshot, older }
}

/// A readout of a Claude Code session `s-1` that has said its model, with the breakdown of it given at `at`.
fn holding(at: u64) -> Readout {
    let mut readout = Readout::default();
    readout.watch(&hello("Claude Code", "s-1"));
    readout.watch(&model("sonnet"));
    readout.watch(&told(snapshot("s-1", at, Some("sonnet")), false));
    readout
}

#[test]
fn a_breakdown_that_was_given_for_this_session_is_held_as_current() {
    let readout = holding(100);
    let held = readout.parts().expect("held");
    assert_eq!((held.fresh, held.snapshot.at), (Fresh::Current, 100));
}

#[test]
fn a_breakdown_of_another_session_agent_or_model_is_not_this_ones() {
    let mut readout = holding(100);
    let before = readout.parts().cloned();
    assert!(!readout.watch(&told(snapshot("s-2", 200, Some("sonnet")), false)), "another session");
    assert!(!readout.watch(&told(snapshot("s-1", 200, Some("opus")), false)), "another model");
    let mut other = snapshot("s-1", 200, Some("sonnet"));
    other.basis.who = Some("omp".into());
    assert!(!readout.watch(&told(other, false)), "another agent");
    assert_eq!(readout.parts().cloned(), before, "none of the three took the place of what was held");
}

#[test]
fn what_was_given_for_one_model_is_gone_when_the_model_is_changed() {
    let mut readout = holding(100);
    readout.watch(&model("opus"));
    assert!(readout.parts().is_none(), "another model has another context");
}

#[test]
fn what_was_given_by_one_agent_is_gone_when_another_comes_up() {
    let mut readout = holding(100);
    readout.watch(&hello("omp", "s-1"));
    assert!(readout.parts().is_none());
}

#[test]
fn a_session_that_begins_forgets_what_the_one_before_was_made_of() {
    let mut readout = holding(100);
    readout.watch(&hello("Claude Code", "s-2"));
    assert!(readout.parts().is_none());
}

#[test]
fn a_breakdown_that_was_made_before_the_held_one_is_a_late_one_and_changes_nothing() {
    let mut readout = holding(200);
    assert!(!readout.watch(&told(snapshot("s-1", 100, Some("sonnet")), false)));
    assert_eq!(readout.parts().map(|held| held.snapshot.at), Some(200));
    assert!(readout.watch(&told(snapshot("s-1", 300, Some("sonnet")), false)), "a newer one is news");
    assert_eq!(readout.parts().map(|held| held.snapshot.at), Some(300));
}

#[test]
fn a_breakdown_that_was_made_before_the_held_one_stays_out_of_the_turn_that_began_after_it_before_the_first_words_and_after_the_totals() {
    // A message of the person began a turn after the held breakdown was made. A breakdown that was made before it (the agent kept it back) is told into that turn, before the first words and again
    // after the totals have moved: it is a late one as any is, and what is held stays the breakdown from before the turn, as older. Only one that is made later is news.
    let mut readout = holding(200);
    readout.watch(&user("and now something else", false));
    let before = readout.parts().cloned();
    assert_eq!(before.as_ref().map(|held| (held.fresh, held.snapshot.at)), Some((Fresh::Older, 200)), "the premise: the turn has begun");
    assert!(!readout.watch(&told(snapshot("s-1", 100, Some("sonnet")), false)), "before the first words");
    readout.watch(&Event::Usage { used: 43_900, size: 200_000, cost: None });
    assert!(!readout.watch(&told(snapshot("s-1", 150, Some("sonnet")), false)), "after the totals");
    assert_eq!(readout.parts().cloned(), before, "what is held is what it was, and as older");
    let Some(Event::ContextParts { parts, older }) = readout.told_parts() else { panic!("the held breakdown is told again") };
    assert_eq!((parts.at, older), (200, true), "a window that comes later is told the same, as older");
    assert!(readout.watch(&told(snapshot("s-1", 300, Some("sonnet")), false)), "a breakdown that is made later is news");
    assert_eq!(readout.parts().map(|held| (held.fresh, held.snapshot.at)), Some((Fresh::Current, 300)));
}

#[test]
fn a_message_of_the_person_makes_it_older_and_a_message_that_only_waits_does_not() {
    let mut readout = holding(100);
    readout.watch(&user("one more", true));
    assert_eq!(readout.parts().map(|held| held.fresh), Some(Fresh::Current), "a queued message has not begun a turn");
    readout.watch(&user("one more", false));
    assert_eq!(readout.parts().map(|held| held.fresh), Some(Fresh::Older));
}

#[test]
fn a_turn_that_takes_up_what_waited_makes_it_older_as_a_message_said_at_rest_does() {
    // A message that waited behind a turn was told when it was said (`queued`) and is told no more when its turn begins: all a window hears of that is `Started`, and it is all it hears of a turn that
    // a report of a helper or the agent's own work begins. The context grows with each of them, so what was said of it before is of an earlier moment.
    let mut readout = holding(100);
    readout.watch(&user("one more", true));
    assert_eq!(readout.parts().map(|held| held.fresh), Some(Fresh::Current), "while it waits");
    readout.watch(&Event::Started);
    assert_eq!(readout.parts().map(|held| (held.fresh, held.snapshot.at)), Some((Fresh::Older, 100)), "its turn has begun");
    // What is asked in that turn is from after it, and a turn that no message began makes it older all the same.
    readout.watch(&told(snapshot("s-1", 200, Some("sonnet")), false));
    assert_eq!(readout.parts().map(|held| (held.fresh, held.snapshot.at)), Some((Fresh::Current, 200)));
    readout.watch(&Event::Started);
    assert_eq!(readout.parts().map(|held| (held.fresh, held.snapshot.at)), Some((Fresh::Older, 200)));
    // Where nothing was said of the context, a turn that begins has nothing to age.
    let mut none = Readout::default();
    none.watch(&hello("Claude Code", "s-1"));
    none.watch(&Event::Started);
    assert!(none.parts().is_none());
}

#[test]
fn an_answer_that_comes_after_a_message_is_current_again() {
    let mut readout = holding(100);
    readout.watch(&user("one more", false));
    readout.watch(&told(snapshot("s-1", 200, Some("sonnet")), false));
    assert_eq!(readout.parts().map(|held| (held.fresh, held.snapshot.at)), Some((Fresh::Current, 200)));
}

#[test]
fn a_compaction_makes_it_older_while_it_runs_and_takes_it_away_when_it_is_said_to_be_done() {
    let mut readout = holding(100);
    readout.watch(&Event::Working { doing: Some("Compacting context\u{2026}".into()), secs: 0 });
    assert_eq!(readout.parts().map(|held| held.fresh), Some(Fresh::Older));
    assert!(readout.watch(&Event::Note { text: "Context compacted".into(), bad: false }), "the breakdown going is news to a window");
    assert!(readout.parts().is_none(), "what was said of a context that is summed up is of one that is not there any more");
}

#[test]
fn a_window_that_comes_later_is_told_what_is_held_and_how_old_it_is() {
    let mut readout = holding(100);
    let current = readout.told_parts().expect("held");
    readout.watch(&user("one more", false));
    let older = readout.told_parts().expect("held");
    let (Event::ContextParts { older: first, .. }, Event::ContextParts { older: second, .. }) = (&current, &older) else { panic!("the event of the parts") };
    assert_eq!((*first, *second), (false, true));
    let mut late = Readout::default();
    late.watch(&hello("Claude Code", "s-1"));
    late.watch(&model("sonnet"));
    late.watch(&older);
    assert_eq!(late.parts().map(|held| held.fresh), Some(Fresh::Older), "the window that came later has the same idea of how old it is");
}

#[test]
fn a_reset_leaves_nothing() {
    let mut readout = holding(100);
    readout.watch(&Event::Reset);
    assert!(readout.parts().is_none());
}

#[test]
fn nothing_is_told_where_nothing_was_given() {
    assert!(Readout::default().told_parts().is_none());
}
