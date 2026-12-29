//! The Stop of ONE helper of the unified `cursor-agent` (2.0.9). A helper is a session of its own on the one connection, so what the Thread asks of the program for it is ACP's `session/cancel` for that session
//! (`VendorAcpQuirks::helper_stop`), and the helper's row carries the Stop (`can_stop`) from the notice of its start. The notices are the shapes that were recorded on 2026-12-04
//! (`cursor_unified_background_helper`); that the real program ends a helper by `session/cancel` was not tried (a real Cursor Agent run is the person's word), so the end is only ever the program's own
//! `subagent_finished`, and a helper that is still at work when the time is out has its Stop given back with a line that says so. No agent runs.

use super::cursor_unified_background_helper::{HELPER, at_work, feed, finished, notice, spawned};
use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use std::time::Duration;

/// The helper of the last roster that the window was told.
fn row(told: &[chat::Event], id: &str) -> Option<Subagent> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Subagents { items } => items.iter().find(|sub| sub.id == id).cloned(),
        _ => None,
    })
}

/// The sessions that the program was asked to cancel, in order: `session/cancel` is a notification, so a line with an `id` is not one.
fn cancels(talk: &Talk) -> Vec<String> {
    talk.sent
        .iter()
        .filter(|line| line["method"] == "session/cancel" && line.get("id").is_none())
        .filter_map(|line| line["params"]["sessionId"].as_str().map(str::to_string))
        .collect()
}

/// The notes that were told, as their words and whether they are red.
fn notes(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter().filter_map(|event| if let chat::Event::Note { text, bad } = event { Some((text.clone(), *bad)) } else { None }).collect()
}

/// A Thread at work whose program told that a helper began.
fn with_a_helper() -> (Talk, chat::ChatLog) {
    let (mut talk, mut window) = at_work();
    talk.hears(spawned(HELPER, "Compute 6 times 7"));
    feed(&mut talk, &mut window);
    (talk, window)
}

#[test]
fn a_helper_that_the_program_told_carries_a_stop_and_a_press_asks_the_program_about_that_session_alone_and_once() {
    let (mut talk, mut window) = with_a_helper();
    let helper = window.subagents.iter().find(|sub| sub.id == HELPER).expect("the helper is a row");
    // A helper that the program told goes on by itself, whatever the turn that began it does (`detached`): it was not before, and a turn that ended showed it stopped while it ran.
    assert!(helper.can_stop && !helper.stopping && helper.detached && helper.task_type.is_none(), "{helper:?}");

    talk.says(chat::Input::StopTask { id: HELPER.into() });
    assert_eq!(cancels(&talk), [HELPER], "the program is asked about the helper's session and about nothing else: {:?}", talk.sent);
    let told = feed(&mut talk, &mut window);
    let asked = row(&told, HELPER).expect("the roster is told again");
    assert!(asked.stopping && asked.status == AgentStatus::Running, "the row says that the program was asked, and still runs: {asked:?}");

    // A second press while the first waits sends nothing more.
    talk.says(chat::Input::StopTask { id: HELPER.into() });
    assert_eq!(cancels(&talk), [HELPER]);
}

#[test]
fn the_helper_ends_by_the_programs_own_word_and_a_stop_that_waited_for_it_leaves_no_line() {
    let (mut talk, mut window) = with_a_helper();
    talk.says(chat::Input::StopTask { id: HELPER.into() });
    feed(&mut talk, &mut window);
    talk.hears(finished(HELPER, "cancelled", 0, 900, ""));
    let told = feed(&mut talk, &mut window);
    assert!(row(&told, HELPER).unwrap().status.is_over(), "the end is the program's notice");
    // The time that the Stop was given runs out afterwards, and nothing is said of a helper that is over.
    talk.later(Duration::from_secs(30));
    talk.ev(Ev::Tick);
    let told = feed(&mut talk, &mut window);
    assert!(notes(&told).is_empty(), "{told:?}");
    // And a press on a helper that is over sends nothing.
    talk.says(chat::Input::StopTask { id: HELPER.into() });
    assert_eq!(cancels(&talk), [HELPER]);
}

#[test]
fn a_helper_that_is_still_at_work_when_the_time_is_out_has_its_stop_back_with_one_line_that_says_so() {
    let (mut talk, mut window) = with_a_helper();
    talk.says(chat::Input::StopTask { id: HELPER.into() });
    feed(&mut talk, &mut window);
    // Not yet: the program has its few seconds, and the row still says that it was asked.
    talk.later(Duration::from_secs(4));
    talk.ev(Ev::Tick);
    let told = feed(&mut talk, &mut window);
    assert!(notes(&told).is_empty(), "{told:?}");
    assert!(window.subagents.iter().find(|sub| sub.id == HELPER).unwrap().stopping);
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    let told = feed(&mut talk, &mut window);
    let said = notes(&told);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1 && said[0].0.contains("did not stop Compute 6 times 7"), "{said:?}");
    let back = window.subagents.iter().find(|sub| sub.id == HELPER).unwrap();
    assert!(!back.stopping && back.can_stop && back.status == AgentStatus::Running, "the Stop is back and the helper is not shown ended: {back:?}");
    // It says it once, and the press that follows asks again.
    talk.later(Duration::from_secs(60));
    talk.ev(Ev::Tick);
    assert!(notes(&feed(&mut talk, &mut window)).is_empty());
    talk.says(chat::Input::StopTask { id: HELPER.into() });
    assert_eq!(cancels(&talk), [HELPER, HELPER]);
}

#[test]
fn a_press_for_what_is_not_a_helper_that_can_be_stopped_sends_nothing() {
    let (mut talk, mut window) = with_a_helper();
    // A helper that the program never told, a press with no name, and the Thread's own session named as a helper (the program's lie must not end its own turn).
    talk.says(chat::Input::StopTask { id: "nobody".into() });
    talk.says(chat::Input::StopTask { id: String::new() });
    talk.hears(spawned("s1", "the Thread itself"));
    feed(&mut talk, &mut window);
    talk.says(chat::Input::StopTask { id: "s1".into() });
    assert_eq!(cancels(&talk), Vec::<String>::new(), "{:?}", talk.sent);
    // A helper that ended first has no Stop to press.
    talk.hears(finished(HELPER, "completed", 0, 100, "42"));
    feed(&mut talk, &mut window);
    talk.says(chat::Input::StopTask { id: HELPER.into() });
    assert_eq!(cancels(&talk), Vec::<String>::new(), "{:?}", talk.sent);
}

#[test]
fn the_row_of_a_helper_is_named_by_its_session_and_the_stop_names_that_session() {
    let (mut talk, mut window) = at_work();
    // The two ids of a notice are one word in the recorded run; when they are not, the helper is the session that it says it is.
    talk.hears(notice(json!({
        "sessionUpdate": "subagent_spawned", "subagent_id": "task-9", "child_session_id": "session-9", "subagent_type": "general-purpose", "description": "Check the lockfile",
    })));
    feed(&mut talk, &mut window);
    assert!(window.subagents.iter().any(|sub| sub.id == "session-9"), "{:?}", window.subagents);
    talk.says(chat::Input::StopTask { id: "session-9".into() });
    assert_eq!(cancels(&talk), ["session-9"]);
}
