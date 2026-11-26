//! A card that held something shuts when it is empty (fix177, `foot_after_chips`, t4). The row over the field has a chip for each of four things that a
//! card holds (`Plan 3/7`, `Agents 2`, `Queue 2`, `Files 3`), and a chip that has nothing to say is gone. The card of a chip that is gone is shut in the
//! SAME frame in which its last line goes, so that no empty card is ever drawn and no `foot_open` names a chip that the row has not (`Hold::keep` is the
//! rule, and the window is where it has to be seen). A card that is open and whose chip is only folded behind `+N` (the pane is made narrow) is not empty:
//! it keeps what it holds and stays open until the person shuts it.

use super::composer_and_bar::frames_of;
use super::edit_and_revert::{Boxes, click_named};
use super::*;
use crate::acp::plan::{AgentStatus, Glance, Subagent};
use crate::chat::How;
use crate::family::{Bar, Kin};
use crate::rail::Look;
use std::cell::RefCell;
use std::rc::Rc;

const PLAN: &str = "chat-foot-chip-plan";
const AGENTS: &str = "chat-foot-chip-agents";
const QUEUE: &str = "chat-foot-chip-queue";
const FILES: &str = "chat-foot-chip-files";
const MORE: &str = "chat-foot-chip-more";

fn message(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

/// A turn at work and what waits behind it: `waiting` messages.
fn at_work_with_the_queue(waiting: usize) -> Vec<Event> {
    let mut told = vec![message("go on", false), Event::Working { doing: Some("Editing".into()), secs: 2 }];
    told.extend((0..waiting).map(|n| message(&format!("then number {n}"), true)));
    told
}

/// A plan of three steps of which `done` are done, and a long answer after it, so that the card of the plan in the Thread is out of sight and the plan is
/// the chip over the field.
fn plan_of(done: usize) -> Vec<Event> {
    let step = |n: usize, what: &str| Step { what: what.into(), status: if n < done { StepStatus::Done } else if n == done { StepStatus::Doing } else { StepStatus::Pending } };
    vec![Event::Plan { steps: vec![step(0, "Read the parser"), step(1, "Change the printer"), step(2, "Run the tests")] }]
}

fn a_long_answer() -> Event {
    Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true }
}

fn hear(cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
    view.update(cx, |view, cx| view.sync(cx));
}

/// One frame, and what is named in it alone (what the probes held before it is forgotten): the frame in which a thing changed, as a person's eye has it.
fn one_frame(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> Boxes {
    crate::probe::forget();
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    boxes_drawn()
}

fn size_to(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(900.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

/// The card is up, and its chip is the one that opened it. Mended to the new fact (his A1116): the chip of the agents and the chip of the plan are not drawn while their card is up
/// (the head of the card says the same words as the chip), and the chips of the queue and of the files stand beside theirs.
fn is_open(view: &Entity<ChatView>, cx: &App, chip: &str, boxes: &Boxes, what: &str) {
    assert_eq!(view.read(cx).foot_open(), Some(chip), "{what}: the card of {chip} is open");
    assert!(boxes.contains_key("chat-foot-card"), "{what}: the card is drawn: {:?}", names_with(boxes, "chat-foot"));
    let aside = chip == AGENTS || chip == PLAN;
    assert_eq!(boxes.contains_key(chip), !aside, "{what}: the chip of a card is drawn beside it unless the head of the card has its words ({chip}): {:?}", names_with(boxes, "chat-foot"));
}

/// What is left when the last line of a card goes, in the frame in which it goes: no card is open, none is drawn, the chip is gone, and the row names
/// nothing that it has not.
fn is_shut_with_its_chip(view: &Entity<ChatView>, cx: &App, chip: &str, boxes: &Boxes, what: &str) {
    assert_eq!(view.read(cx).foot_open(), None, "{what}: no card is open, and none names {chip}");
    assert!(!boxes.contains_key("chat-foot-card"), "{what}: no card is drawn, empty or not: {:?}", names_with(boxes, "chat-"));
    assert!(!boxes.contains_key(chip), "{what}: {chip} is gone with its last line: {:?}", names_with(boxes, "chat-foot"));
}

#[gpui_kit::test]
fn the_card_of_the_queue_shuts_in_the_frame_in_which_the_last_message_that_waited_is_taken_back(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work_with_the_queue(2));
    cx.update_window(handle, |_, window, cx| {
        let open = foot_height::drawn_with_card(window, cx, &view, QUEUE, 860.0);
        is_open(&view, cx, QUEUE, &open, "two wait");
        hear(cx, &terminal, &view, vec![Event::Unqueued { at: 0 }]);
        let one = one_frame(window, cx, &view);
        is_open(&view, cx, QUEUE, &one, "one is taken back, one waits: the card has a line left");
        hear(cx, &terminal, &view, vec![Event::Unqueued { at: 0 }]);
        let none = one_frame(window, cx, &view);
        is_shut_with_its_chip(&view, cx, QUEUE, &none, "the last is taken back");
        assert!(!none.contains_key("chat-queued-strip"), "and no line of it is drawn");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_the_queue_shuts_in_the_frame_in_which_the_last_message_that_waited_is_sent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work_with_the_queue(1));
    cx.update_window(handle, |_, window, cx| {
        let open = foot_height::drawn_with_card(window, cx, &view, QUEUE, 860.0);
        is_open(&view, cx, QUEUE, &open, "one waits");
        // The turn is over and the next begins with the message that waited: what waited is no longer waiting.
        hear(cx, &terminal, &view, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 3 }, Event::Started]);
        let sent = one_frame(window, cx, &view);
        is_shut_with_its_chip(&view, cx, QUEUE, &sent, "the last is sent");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_the_plan_shuts_in_the_frame_in_which_the_plan_is_done_and_in_the_one_in_which_the_turn_ends(cx: &mut TestAppContext) {
    let mut told = vec![message("make a plan", false)];
    told.extend(plan_of(1));
    told.push(a_long_answer());
    told.push(Event::Working { doing: Some("Editing".into()), secs: 2 });
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        let open = foot_height::drawn_with_card(window, cx, &view, PLAN, 860.0);
        is_open(&view, cx, PLAN, &open, "a plan at work");
        hear(cx, &terminal, &view, plan_of(3));
        let done = one_frame(window, cx, &view);
        is_shut_with_its_chip(&view, cx, PLAN, &done, "every step is done");
        assert!(!done.contains_key("plan-strip"), "and nothing of the plan is drawn over the field");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_the_plan_shuts_in_the_frame_in_which_the_turn_that_had_it_ends(cx: &mut TestAppContext) {
    let mut told = vec![message("make a plan", false)];
    told.extend(plan_of(1));
    told.push(a_long_answer());
    told.push(Event::Working { doing: Some("Editing".into()), secs: 2 });
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        let open = foot_height::drawn_with_card(window, cx, &view, PLAN, 860.0);
        is_open(&view, cx, PLAN, &open, "a plan at work");
        hear(cx, &terminal, &view, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
        let over = one_frame(window, cx, &view);
        is_shut_with_its_chip(&view, cx, PLAN, &over, "the turn is over");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_the_files_shuts_in_the_frame_in_which_the_last_offer_is_taken_and_in_the_one_in_which_it_is_turned_down(cx: &mut TestAppContext) {
    for taken in [true, false] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![message("read them", false), Event::Said { text: "Read.".into(), fresh: true }]);
        cx.update_window(handle, |_, window, cx| {
            let files: Vec<String> = ["offer_a.rs", "offer_b.rs"].iter().map(|name| a_file(name).to_string_lossy().into_owned()).collect();
            view.update(cx, |view, cx| view.set_suggested_files(files.clone(), cx));
            let open = foot_height::drawn_with_card(window, cx, &view, FILES, 860.0);
            let what = if taken { "taken" } else { "turned down" };
            is_open(&view, cx, FILES, &open, "two are offered");
            for (at, path) in files.iter().enumerate() {
                if taken {
                    view.update(cx, |view, cx| view.accept_suggested_file(path.clone(), cx));
                } else {
                    view.update(cx, |view, cx| view.dismiss_suggestion(path.clone(), cx));
                }
                let after = one_frame(window, cx, &view);
                if at == 0 {
                    is_open(&view, cx, FILES, &after, &format!("one {what}, one is left"));
                } else {
                    is_shut_with_its_chip(&view, cx, FILES, &after, &format!("the last one {what}"));
                    assert!(!after.contains_key("chat-suggest-file-0"), "and no offer of it is drawn");
                }
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_card_of_the_agents_shuts_in_the_frame_in_which_the_last_pane_is_closed(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told: Rc<RefCell<Bar>> = Rc::new(RefCell::new(Bar::default()));
        let held = told.clone();
        view.update(cx, |view, _| view.set_family_source(Rc::new(move |_| held.borrow().clone())));
        let kin = |pane: u32, name: &str, look: Look| Kin { pane, name: name.into(), look, said: Some("Reading the parser".into()), offers: None, how: None, mark: None, held: None };
        *told.borrow_mut() = Bar::new(vec![kin(4, "reader", Look::Working), kin(5, "writer", Look::Done)], None);
        let open = foot_height::drawn_with_card(window, cx, &view, AGENTS, 860.0);
        is_open(&view, cx, AGENTS, &open, "two panes");
        *told.borrow_mut() = Bar::new(vec![kin(5, "writer", Look::Done)], None);
        let one = one_frame(window, cx, &view);
        is_open(&view, cx, AGENTS, &one, "one is closed, one is open: the chip stays while a pane is open, and so does its card");
        *told.borrow_mut() = Bar::default();
        let none = one_frame(window, cx, &view);
        is_shut_with_its_chip(&view, cx, AGENTS, &none, "the last pane is closed");
        assert!(!names_with(&none, "chat-family-").iter().any(|name| name.starts_with("chat-family-row")), "and no row of it is drawn: {:?}", names_with(&none, "chat-family-"));
    })
    .unwrap();
}

fn a_helper(id: &str, what: &str, status: AgentStatus) -> Subagent {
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
    }
}

/// The card of the agents of a Thread whose own agent has helpers (not panes of the window) shuts when the last of them goes too: the roster is listed
/// while one runs, and not after the turn.
#[gpui_kit::test]
fn the_card_of_the_agents_shuts_when_the_last_helper_of_the_threads_own_agent_is_gone_with_the_turn(cx: &mut TestAppContext) {
    let mut told = vec![message("look around", false), Event::Subagents { items: vec![a_helper("a-1", "Read the parser", AgentStatus::Running)] }];
    told.push(Event::Working { doing: Some("Reading".into()), secs: 1 });
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        let open = foot_height::drawn_with_card(window, cx, &view, AGENTS, 860.0);
        is_open(&view, cx, AGENTS, &open, "one helper runs");
        hear(cx, &terminal, &view, vec![Event::Subagents { items: Vec::new() }, Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
        let over = one_frame(window, cx, &view);
        is_shut_with_its_chip(&view, cx, AGENTS, &over, "the helpers are gone and the turn is over");
    })
    .unwrap();
}

/// A card that is open and whose chip no longer fits (the pane is made narrow) is not empty: its chip is behind `+N`, and the card stays open with what it
/// holds until the person shuts it. It does not shut by itself, not in the frame of the resize and not in the ten after it, and when the pane is wide again
/// its chip is back and the card is as it was.
#[gpui_kit::test]
fn a_card_that_is_open_when_its_chip_is_folded_behind_the_chip_that_says_how_many_keeps_what_it_holds_and_stays_open(cx: &mut TestAppContext) {
    // The pill keeps its share of the foot line while it is drawn, which is while the agent waits for its provider (A933a): that is the state in which 360 points have no room for the chip.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, super::pill_goes::with_the_pill(super::edit_and_revert::at_work_with_everything_over_the_card()));
    cx.update_window(handle, |_, window, cx| {
        for chip in [QUEUE, AGENTS] {
            let wide = foot_height::drawn_with_card(window, cx, &view, chip, 860.0);
            is_open(&view, cx, chip, &wide, "wide");
            let held_wide: Vec<String> = names_with(&wide, if chip == QUEUE { "chat-queued-" } else { "chat-subagent" });
            assert!(!held_wide.is_empty(), "the card of {chip} holds lines: {:?}", names_with(&wide, "chat-"));

            // The frames of the resize: the window is told its size and draws; the row learns the width a frame late, and the card does not shut in any of them.
            window.resize(gpui_kit::size(px(360.0), px(900.0)));
            window.bounds_changed(cx);
            for frame in 0..3 {
                view.update(cx, |_, cx| cx.notify());
                window.render_frame(cx);
                assert_eq!(view.read(cx).foot_open(), Some(chip), "the card of {chip} is open in frame {frame} of the resize");
            }
            let first = one_frame(window, cx, &view);
            assert!(first.contains_key(MORE) && !first.contains_key(chip), "{chip} is behind `+N` at 360: {:?}", names_with(&first, "chat-foot"));
            assert_eq!(view.read(cx).foot_open(), Some(chip), "the card of {chip} is open once its chip is behind `+N`");
            for _ in 0..10 {
                view.update(cx, |_, cx| cx.notify());
                window.render_frame(cx);
            }
            let narrow = frames_of(window, cx);
            assert_eq!(view.read(cx).foot_open(), Some(chip), "and ten frames after it, with its chip behind `+N`");
            assert!(narrow.contains_key("chat-foot-card"), "the card is drawn: {:?}", names_with(&narrow, "chat-foot"));
            let held_narrow: Vec<String> = names_with(&narrow, if chip == QUEUE { "chat-queued-" } else { "chat-subagent" });
            assert!(!held_narrow.is_empty(), "it holds what it held: {:?}", names_with(&narrow, "chat-"));

            size_to(window, cx, 860.0);
            let wide_again = frames_of(window, cx);
            is_open(&view, cx, chip, &wide_again, "wide again");
            // Shut by a press for the next round: on its chip, and where the chip is not drawn while its card is up (the agents, his A1116) on the head of the card, which is the roster's here.
            click_named(window, cx, if chip == AGENTS { "chat-subagents-pill" } else { chip });
            assert_eq!(view.read(cx).foot_open(), None);
        }
    })
    .unwrap();
}
