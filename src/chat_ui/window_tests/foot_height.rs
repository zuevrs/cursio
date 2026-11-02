//! How tall the place over the field is (build125, `foot_stack_calm`; the owner's words of 2026-11-02: "the place by the field fills up fast with
//! offers, agents, plans and the rest"). Everything that can stand between the last row of the Thread and the card of the field is measured by the
//! boxes it is drawn in, on the busiest feet that a Thread can have, at three widths in a pane 600 points high: it is ONE row (40 points) from 700
//! points up, and two rows (80) under it.
//!
//! The foot of a Thread that is at work and the foot of one that is at rest are not the same thing (the pills over the field of a Thread at rest
//! are not drawn while it works, and the plan, the roster and the queued lines are for its turn), so the busiest of each is drawn: each has what the
//! other has not.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::*;
use crate::acp::plan::{AgentStatus, Glance, Subagent};
use crate::chat_ui::branch_chip::{BranchChip, BranchTone};
use std::rc::Rc;

/// The names of everything that can be drawn over the card of the field, as a script knows each: the names of the strips and pills of today and of
/// the row that takes their place. A piece counts when its top is over the card's top (the working line, which stands half over the edge, counts
/// by the part that is over it).
const OVER_THE_CARD: [&str; 14] = [
    "chat-subagents-card",
    "chat-subagents-pill",
    "chat-family-card",
    "plan-strip",
    "chat-queued-strip",
    "chat-suggest-file-",
    "chat-suggest-error",
    "chat-above-commit",
    "chat-above-branch",
    "chat-above-localhost",
    "chat-git-bar",
    "chat-edge",
    "chat-foot-row",
    "chat-foot-chip-",
];

/// The widths at which the foot is looked at, and how tall everything over the card may be at each (the pane is 600 high).
pub(super) const WIDTHS: [(f32, f32); 3] = [(410.0, 80.0), (700.0, 40.0), (1100.0, 40.0)];

/// The window `width` wide and `height` high, drawn until it settles, and the boxes of what is named in it.
pub(super) fn drawn_in(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// How far the card of the field is under the top of the highest piece that stands over it: what the foot takes of the pane, in points. The
/// room round the pieces counts only where a piece is (the card's own gap under the last piece is none of it).
pub(super) fn height_over_the_card(boxes: &Boxes) -> f32 {
    let card = boxes["chat-field"];
    let top = boxes
        .iter()
        .filter(|(name, _)| OVER_THE_CARD.iter().any(|piece| name.starts_with(piece)))
        .filter(|(_, at)| at.1 < card.1 && at.3 > 0.0)
        .map(|(_, at)| at.1)
        .fold(card.1, f32::min);
    card.1 - top
}

/// The window at this width with the card of a chip open over the row: drawn, the chip pressed as a hand presses it (unless its card is up already: a
/// second press would shut it), and drawn again. The plan, the helpers, the queued lines and the offered files are in a card that a chip opens
/// (build125), so a test that looks into one opens it first, and a chip that is not in the row is the fault it says.
pub(in crate::chat_ui) fn drawn_with_card(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, chip: &str, width: f32) -> Boxes {
    let boxes = drawn_at(window, cx, width);
    assert!(boxes.contains_key(chip), "{chip} is in the row at {width}: {:?}", names_with(&boxes, "chat-foot"));
    if view.read(cx).foot_open() != Some(chip) {
        click_named(window, cx, chip);
    }
    drawn_at(window, cx, width)
}

/// The same where the window is the size that the test gave it (no resize): the frames drawn with the card of the chip open, which is pressed if it is not up.
pub(in crate::chat_ui) fn frames_with_card(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, chip: &str) -> Boxes {
    let boxes = frames_of(window, cx);
    assert!(boxes.contains_key(chip), "{chip} is in the row: {:?}", names_with(&boxes, "chat-foot"));
    if view.read(cx).foot_open() != Some(chip) {
        click_named(window, cx, chip);
    }
    frames_of(window, cx)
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
        glance: Some(Glance { tool_count: 2, tokens: 900, millis: 600, tool: None, intent: None }),
    }
}

/// A turn that is at work with a plan of seven steps of which three are done, six helpers of which two run, and two messages that wait: what may
/// stand over the card of a Thread at work, short of what asks something of the person.
pub(super) fn busiest_at_work() -> Vec<Event> {
    let step = |what: &str, status: StepStatus| Step { what: what.into(), status };
    vec![
        Event::User { text: "dock it".into(), queued: false, files: Vec::new() },
        Event::Plan {
            steps: vec![
                step("Look at the code", StepStatus::Done),
                step("Read the tests", StepStatus::Done),
                step("Write the plan", StepStatus::Done),
                step("Change the parser", StepStatus::Doing),
                step("Change the printer", StepStatus::Pending),
                step("Run the tests", StepStatus::Pending),
                step("Write the notes", StepStatus::Pending),
            ],
        },
        // The agent has gone on with a long answer since: the card of the plan is out of sight, which is when the plan is over the field.
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Subagents {
            items: vec![
                helper("a-1", "Read the parser", AgentStatus::Running),
                helper("a-2", "Write the tests", AgentStatus::Running),
                helper("a-3", "Read the printer", AgentStatus::Completed),
                helper("a-4", "Read the lexer", AgentStatus::Completed),
                helper("a-5", "Read the docs", AgentStatus::Completed),
                helper("a-6", "Read the config", AgentStatus::Failed),
            ],
        },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
        Event::User { text: "a message that waits".into(), queued: true, files: Vec::new() },
        Event::User { text: "and a second one".into(), queued: true, files: Vec::new() },
    ]
}

/// A turn that is over: two files changed, a server that the answer names, and a long answer after them, so that the card of the changes is
/// out of sight and the commit is over the field instead.
pub(super) fn busiest_at_rest() -> Vec<Event> {
    let edit = |id: &str, path: &str| {
        [
            Event::ToolBegan { id: id.into(), title: format!("Editing {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded {
                id: id.into(),
                title: format!("Edited {path}"),
                ok: true,
                details: vec![Detail::File(path.into()), Detail::Removed("old".into()), Detail::Added("new".into())],
                stopped: false,
            },
        ]
    };
    let mut said = vec![Event::User { text: "fix it".into(), queued: false, files: Vec::new() }];
    said.extend(edit("t1", "src/app.rs"));
    said.extend(edit("t2", "web/app.tsx"));
    said.extend([
        Event::Said { text: "Done. The page is up on http://localhost:3000/ now.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
        Event::User { text: "and now tell me about it".into(), queued: false, files: Vec::new() },
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]);
    said
}

/// Three files that the agent read, offered over the field, and one that the person attached to the message: what the window of the Thread is told,
/// as it is told it. The branch chip is the window's to say, so a source says it.
pub(super) fn offer_and_attach(cx: &mut TestAppContext, view: &Entity<ChatView>, branch: bool) {
    let offered: Vec<String> = ["offer_a.rs", "offer_b.rs", "offer_c.rs"].iter().map(|name| a_file(name).to_string_lossy().into_owned()).collect();
    let attached = a_file("attached.txt");
    view.update(cx, |view, cx| {
        view.set_suggested_files(offered, cx);
        view.attach(std::slice::from_ref(&attached), cx);
        if branch {
            view.set_branch_source(Rc::new(|_: &gpui_kit::App| Some(BranchChip { words: "#13 \u{b7} 2 checks running".into(), tone: Some(BranchTone::Waiting) })));
        }
    });
}

/// Draws the busiest foot of each kind at the three widths, and says how tall everything over the card is: `(state, width, height, most)`.
fn measured(cx: &mut TestAppContext) -> Vec<(&'static str, f32, f32, f32)> {
    let mut measured = Vec::new();
    for (state, events) in [("at work", busiest_at_work()), ("at rest", busiest_at_rest())] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
        offer_and_attach(cx, &view, state == "at rest");
        cx.update_window(handle, |_, window, cx| {
            for (width, most) in WIDTHS {
                let boxes = drawn_in(window, cx, width, 600.0);
                let height = height_over_the_card(&boxes);
                let pieces: Vec<String> = boxes.iter().filter(|(name, at)| OVER_THE_CARD.iter().any(|piece| name.starts_with(piece)) && at.1 < boxes["chat-field"].1).map(|(name, at)| format!("{name} y={:.0} h={:.0}", at.1, at.3)).collect();
                println!("foot {state} at {width}: {height:.0} points over the card (at most {most}); pieces: {}", pieces.join(", "));
                measured.push((state, width, height, most));
            }
        })
        .unwrap();
    }
    measured
}

#[gpui_kit::test]
fn foot_height_is_bounded(cx: &mut TestAppContext) {
    let measured = measured(cx);
    let too_tall: Vec<String> = measured.iter().filter(|(_, _, height, most)| height > most).map(|(state, width, height, most)| format!("{state} at {width}: {height:.0} > {most}")).collect();
    assert!(too_tall.is_empty(), "the foot is taller than a row (everything over the card is one row from 700 points up, two under): {too_tall:?}");
}
