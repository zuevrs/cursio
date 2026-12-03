//! The roster of subagents over the field after the turn that had them at work (b631, `fix171`). A turn that is over, with nothing in the roster at
//! work, has no roster: it hung over the field after every turn in which an agent started subagents and never said the end of one, with its spinner
//! and "1/2 running". A subagent that runs as a job of its own goes on after the turn, and the roster with it, until it is stopped.
use super::follow_and_line::{Boxes, drawn, hear};
use super::*;
use crate::acp::plan::{AgentStatus, Subagent};

fn child(id: &str, status: AgentStatus, detached: bool) -> Subagent {
    Subagent { id: id.into(), agent: "explore".into(), description: format!("Look at {id}"), task: format!("Look at {id}"), status, detached, ..Subagent::default() }
}

fn a_turn_with_two_subagents_at_work() -> Vec<Event> {
    vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "look at both".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Looking at both.".into(), fresh: true },
        Event::Subagents { items: vec![child("a-1", AgentStatus::Running, false), child("a-2", AgentStatus::Running, false)] },
        Event::Working { doing: Some("Reading".into()), secs: 1 },
    ]
}

fn ends() -> Vec<Event> {
    vec![Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]
}

/// The roster is over the field as the chip `Agents` of the row (build125), which opens it: its card is shut here, so the chip is what says it is up.
fn has_roster(boxes: &Boxes) -> bool {
    boxes.contains_key("chat-foot-chip-agents")
}

#[gpui_kit::test]
fn the_roster_is_gone_when_the_turn_that_had_the_subagents_at_work_is_over(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_with_two_subagents_at_work());
    assert!(has_roster(&drawn(cx, handle, &view)), "the roster is up while the turn goes on");
    hear(cx, handle, &terminal, &view, ends());
    let boxes = drawn(cx, handle, &view);
    assert!(!has_roster(&boxes), "no subagent is at work and the turn is over: {:?}", names_with(&boxes, "chat-subagent"));
}

#[gpui_kit::test]
fn a_roster_is_up_in_a_turn_that_goes_on_though_every_subagent_in_it_has_ended(cx: &mut TestAppContext) {
    let mut told = a_turn_with_two_subagents_at_work();
    told.push(Event::Subagents { items: vec![child("a-1", AgentStatus::Completed, false), child("a-2", AgentStatus::Failed, false)] });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    assert!(has_roster(&drawn(cx, handle, &view)), "while the agent works it says how they came out");
}

#[gpui_kit::test]
fn a_job_of_its_own_keeps_the_roster_after_the_turn_and_stopping_it_takes_the_roster_away(cx: &mut TestAppContext) {
    let mut told = a_turn_with_two_subagents_at_work();
    told.push(Event::Subagents { items: vec![child("j-1", AgentStatus::Running, true)] });
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    drawn(cx, handle, &view);
    hear(cx, handle, &terminal, &view, ends());
    assert!(has_roster(&drawn(cx, handle, &view)), "a job goes on after its turn, and the roster with it");
    view.update(cx, |view, _| {
        view.cancelled_subagents.insert("j-1".to_string());
    });
    let boxes = drawn(cx, handle, &view);
    assert!(!has_roster(&boxes), "the job that was stopped is not at work, and the turn is over: {:?}", names_with(&boxes, "chat-subagent"));
}

#[gpui_kit::test]
fn a_stop_is_forgotten_with_the_subagent_that_left_the_roster_so_that_an_id_that_comes_again_is_not_shown_stopped(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_turn_with_two_subagents_at_work());
    drawn(cx, handle, &view);
    view.update(cx, |view, _| {
        view.cancelled_subagents.insert("a-1".to_string());
    });
    hear(cx, handle, &terminal, &view, vec![Event::Subagents { items: vec![child("a-1", AgentStatus::Running, false), child("a-2", AgentStatus::Running, false)] }]);
    drawn(cx, handle, &view);
    assert!(cx.update(|cx| view.read(cx).cancelled_subagents.contains("a-1")), "a stop stays for as long as the subagent is in the roster");
    // The agent tells the roster again with the stopped one gone: the stop goes with it.
    hear(cx, handle, &terminal, &view, vec![Event::Subagents { items: vec![child("a-2", AgentStatus::Running, false)] }]);
    drawn(cx, handle, &view);
    assert!(!cx.update(|cx| view.read(cx).cancelled_subagents.contains("a-1")), "the stop of a subagent that is not in the roster is forgotten");
    // A subagent of the same id that comes later is another's, and is not taken for the one that was stopped.
    hear(cx, handle, &terminal, &view, vec![Event::Subagents { items: vec![child("a-1", AgentStatus::Running, false), child("a-2", AgentStatus::Running, false)] }]);
    drawn(cx, handle, &view);
    assert!(!cx.update(|cx| view.read(cx).cancelled_subagents.contains("a-1")), "it is not shown stopped");
}
