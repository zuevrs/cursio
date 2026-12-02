//! The band between the end of the Thread and the card of the field (fix177, `foot_after_chips`, t2; mended to the new fact by fix206). The pictures of
//! `golden_chat_docks_*` of r159 show the last row, or the line `Working`, 90 to 220 points above the row of chips, while the scenes of `build125` show the row
//! 15 points under the line. Either the scene leaves the list where it was, or a real Thread keeps a hole after the foot has changed. This test measures it: a
//! Thread of 24 rows that follows its end, in a pane that is not tall and in one that is, goes through everything that can change the foot (a first chip, a second
//! and a third, a taller pane, a shorter one, a card opened and shut, the plan done and its chip gone), and after each step the distance from the end of what the
//! Thread shows (the bottom of the last row, or of the line under it) to the top of the card is read, and read again in a window that is opened in that very state.
//! Since fix206 the chips and the working line are ONE line on the card's top edge that is out of the flow, so the row of chips has no place of its own to be
//! measured to: the card's top is the foot, whatever the line holds.
//!
//! What may stand there is the line (`live_line::ROOM`) and the list's own room under its last row (`END`) (the row's own air over the field, which was 8 points,
//! is gone with the row), and, in a pane of `rest::TALL` or more while the agent is at work, the room that the Thread rests on by design (`rest.rs`: the end of an answer
//! that is being written rests half way down the pane, as Cursor's does, and the room goes when the turn is over). The room is the rest's own and is the
//! same whatever the row does, so for a tall pane the test asks that the distance is what a window opened in the same state shows: a band that is
//! kept by what came before is the fault.

use super::edit_and_revert::click_named;
use super::follow_and_line::{Boxes, hear, thread_at_work};
use super::follow_idle::{frames, moment};
use super::*;
use crate::acp::plan::{AgentStatus, Glance, Subagent};
use crate::chat_ui::live_line::ROOM;

fn message(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

fn helper(id: &str, what: &str, status: AgentStatus) -> Subagent {
    Subagent {
        id: id.into(),
        index: 0,
        agent: "explore".into(),
        source: "bundled".into(),
        description: what.into(),
        status,
        task: "look".into(),
        assignment: String::new(),
        session_file: None,
        parent_call: None,
        detached: false,
        glance: Some(Glance { tool_count: 2, tokens: 900, millis: 600, tool: None, intent: None, ..Default::default() }),
        ..Subagent::default()
    }
}

fn plan_of(done: usize) -> Event {
    let step = |n: usize, what: &str| Step { what: what.into(), status: if n < done { StepStatus::Done } else if n == done { StepStatus::Doing } else { StepStatus::Pending } };
    Event::Plan { steps: vec![step(0, "Read the parser"), step(1, "Change the printer"), step(2, "Run the tests")] }
}

/// One thing that happens to the foot of the Thread, and the size of the pane after it.
struct Change {
    label: &'static str,
    /// What the agent says or the window is told.
    told: Vec<Event>,
    /// How tall the pane is after it.
    height: f32,
    /// The chip that is pressed (and its card shut again by Escape), if one is.
    card: Option<&'static str>,
}

/// The steps for a pane of `height` points to begin with: the line at the end, then the row.
fn steps(height: f32) -> Vec<Change> {
    let long = Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true };
    vec![
        Change { label: "no chip yet", told: Vec::new(), height, card: None },
        Change { label: "the row comes with a first chip", told: vec![message("and then this", true)], height, card: None },
        Change {
            label: "a second and a third chip come",
            told: vec![plan_of(1), long, Event::Subagents { items: vec![helper("a-1", "Read the parser", AgentStatus::Running), helper("a-2", "Write the tests", AgentStatus::Running)] }],
            height,
            card: None,
        },
        Change { label: "the pane is made taller", told: Vec::new(), height: height + 80.0, card: None },
        Change { label: "the pane is made shorter", told: Vec::new(), height: height - 80.0, card: None },
        Change { label: "a card is opened and shut", told: Vec::new(), height: height - 80.0, card: Some("chat-foot-chip-queue") },
        Change { label: "the plan is done and its chip goes", told: vec![plan_of(3)], height: height - 80.0, card: None },
    ]
}

/// What was read in the frame after a step.
#[derive(Debug, Clone)]
struct Reading {
    label: String,
    height: f32,
    /// How far the end of what the Thread shows is above the top of the card of the field.
    gap: f32,
    /// Where that end is, and where the foot of the list is, from the top of the pane.
    end: f32,
    foot: f32,
    chips: bool,
    line: bool,
    follows: bool,
}

/// The distance from the end of what the Thread shows to the top of the card, as the last frame drew it.
fn read(cx: &mut TestAppContext, view: &Entity<ChatView>, boxes: &Boxes, label: &str, height: f32) -> Reading {
    let (end_of_row, follows) = cx.update(|cx| {
        let this = view.read(cx);
        let last = crate::chat_ui::list_slots::last_drawn(&this.slots).expect("a row is drawn");
        let (_, bottom) = this.spans.borrow().span_of(last).expect("the last row is drawn");
        (bottom, this.list.read(cx).is_following_tail())
    });
    let line = boxes.get("chat-live-line").map(|line| line.1 + line.3);
    let end = line.map_or(end_of_row, |line| line.max(end_of_row));
    let row = boxes.get("chat-foot-row");
    // Mended to the new fact (fix206): the foot is the top of the card, where the row stood over it before; the row stands on the edge and has no top of its own to measure to.
    let foot = boxes["chat-field"].1;
    Reading { label: label.into(), height, gap: foot - end, end, foot, chips: row.is_some(), line: line.is_some(), follows }
}

/// The Thread of 24 rows at work, taken through the steps in a window `height` points tall: what each step leaves.
fn go_through(cx: &mut TestAppContext, height: f32) -> Vec<(Vec<Event>, Reading)> {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(8));
    effort_card_frames::bring_to_front(cx, handle);
    let mut said = thread_at_work(8);
    let mut readings = Vec::new();
    // Time goes by so that the line has come and what moves has settled, as it has for a person who looks a moment after.
    let settle = |cx: &mut TestAppContext, height: f32| {
        moment(cx, 300);
        frames(cx, handle, &view, height);
        moment(cx, 800);
        frames(cx, handle, &view, height)
    };
    let mut boxes = settle(cx, height);
    readings.push((said.clone(), read(cx, &view, &boxes, "the Thread at work, no chip", height)));
    for step in steps(height).into_iter().skip(1) {
        if !step.told.is_empty() {
            said.extend(step.told.clone());
            hear(cx, handle, &terminal, &view, step.told.clone());
        }
        boxes = settle(cx, step.height);
        if let Some(chip) = step.card {
            cx.update_window(handle, |_, window, cx| click_named(window, cx, chip)).unwrap();
            boxes = settle(cx, step.height);
            readings.push((said.clone(), read(cx, &view, &boxes, &format!("{}: open", step.label), step.height)));
            cx.update_window(handle, |_, window, cx| {
                let focus = view.read(cx).focus.clone();
                window.focus(&focus, cx);
                window.render_frame(cx);
                window.press("escape", cx);
            })
            .unwrap();
            boxes = settle(cx, step.height);
            readings.push((said.clone(), read(cx, &view, &boxes, &format!("{}: shut", step.label), step.height)));
        } else {
            readings.push((said.clone(), read(cx, &view, &boxes, step.label, step.height)));
        }
    }
    readings
}

/// The same state in a window that is opened in it: what a person sees on a first look.
fn opened_in(cx: &mut TestAppContext, said: Vec<Event>, height: f32) -> Reading {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    effort_card_frames::bring_to_front(cx, handle);
    moment(cx, 300);
    frames(cx, handle, &view, height);
    moment(cx, 800);
    let boxes = frames(cx, handle, &view, height);
    read(cx, &view, &boxes, "fresh", height)
}

fn describe(readings: &[(Vec<Event>, Reading)]) -> String {
    readings.iter().map(|(_, r)| format!("{}: {:.0} high, gap {:.1}, end {:.1}, foot {:.1}, chips {}, line {}, follows {}", r.label, r.height, r.gap, r.end, r.foot, r.chips, r.line, r.follows)).collect::<Vec<_>>().join("\n")
}

/// The distance from the end of the Thread to the card, after every change that the foot of a Thread has, in a pane that is not tall and in one that is
/// (the pane is the owner's: `rest.rs` lets a Thread that is at work rest its end half-way up from 700 points, so the room under the end is the rest's own there,
/// and it keeps the end at the card in a pane under that). In a pane that is not tall nothing rests under the end: what stands between the end of the Thread and
/// the card is the working line and the list's own room, whatever came before, which is the bound that the owner's words ask for. Mended to the new fact (fix206):
/// the bound had the row's air of 8 points (`AIR`) and the distance was read to the top of the row of chips; the row is on the card's edge now, takes no air and is no
/// place to read to, and the end of the Thread is as far from the card as it was from the row. In a tall pane the room is the rest's, so the proof is that it is the
/// same room that a window opened in the same state has: no old place of the list is kept. The list follows its end in both, after every step.
fn the_end_of_the_thread_is_no_further_from_the_card_in_a_pane(cx: &mut TestAppContext, height: f32) {
    let readings = go_through(cx, height);
    println!("a pane {height} points tall:\n{}", describe(&readings));
    let tall = height >= crate::chat_ui::rest::TALL;
    let most = ROOM + END;
    for (_, r) in &readings {
        assert!(r.follows, "{height}: {}: the list follows its end", r.label);
        if !tall {
            assert!(r.gap <= most + 1.0, "{height}: {}: the end of the Thread is {:.1} points over the card, and the line and the list's own room are {most}", r.label, r.gap);
        }
    }
    for (said, r) in &readings {
        let now = opened_in(cx, said.clone(), r.height);
        println!("{height}: fresh {}: gap {:.1} (history {:.1})", r.label, now.gap, r.gap);
        assert!((now.gap - r.gap).abs() <= 2.0, "{height}: {}: {:.1} points after what came before and {:.1} in a window opened in that state", r.label, r.gap, now.gap);
    }
}

// One test for each of the two panes: the line comes after its own 300 ms and what moves (the room that the Thread rests on, the end that is followed) settles
// in the time of the stepped clock, which is what each reading waits for, so no wait is cut; the pane of 600 and the pane of 836 each took 12 seconds alone
// (both in one test, 25) and are dealt apart.
#[gpui_kit::test]
fn the_end_of_the_thread_is_no_further_from_the_card_than_the_line_after_any_change_of_the_foot_and_never_depends_on_what_came_before_in_a_pane_that_is_not_tall(cx: &mut TestAppContext) {
    the_end_of_the_thread_is_no_further_from_the_card_in_a_pane(cx, 600.0);
}

#[gpui_kit::test]
fn the_end_of_the_thread_is_no_further_from_the_card_than_the_line_after_any_change_of_the_foot_and_never_depends_on_what_came_before_in_a_tall_pane(cx: &mut TestAppContext) {
    the_end_of_the_thread_is_no_further_from_the_card_in_a_pane(cx, 836.0);
}
