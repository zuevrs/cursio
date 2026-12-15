//! The tray of a pill stands over the row while its pill stays in the row, lit (his A1146f, pack_composer_popups_like_cursor_1127: Cursor's agents pill does not leave its row when its tray opens,
//! and the tray floats over it). It was the other way (A1116): the card of the agents and the card of the plan were the open state of their chip, the chip was not drawn while the card stood and a
//! strip that held nothing else was not drawn either, so that the card ended on the field's top edge; those tests held that "tab", and they are mended to the new fact, which is the opposite: the
//! pill is in the box it had before, while the tray is open and after it is shut, and the tray ends over the row. The head of the agents' tray (`1 worker started`) and the head of the plan's tray are
//! still what a press shuts it by, and the queue's tray still says other words than its pill does. What is read is where the window put its named boxes, and no look is pinned. No agent runs: the
//! window is told the panes by hand.

use super::composer_and_bar::frames_of;
use super::edit_and_revert::{click_named, drawn_at};
use super::family_one_box::same;
use super::foot_ask_opens::{listen, say, size_to};
use super::foot_height::busiest_at_work;
use super::*;
use crate::family::Kin;
use crate::rail::Look;

const AGENTS: &str = "chat-foot-chip-agents";
const PLAN: &str = "chat-foot-chip-plan";
const QUEUE: &str = "chat-foot-chip-queue";

/// A worker that is over and well: the head of a tray that holds only it says `1 worker started`.
fn done(pane: u32, name: &str) -> Kin {
    Kin { pane, name: name.into(), look: Look::Done, said: Some("Settings page written".into()), offers: None, how: None, mark: None, held: None }
}

/// A turn at work with one message that waits: the pill `Queue 1`.
fn one_line_waits() -> Vec<Event> {
    vec![
        Event::User { text: "dock it".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
        Event::User { text: "a message that waits".into(), queued: true, files: Vec::new() },
    ]
}

/// A turn at work that has a plan of three steps and nothing else over the field: the card of the plan is out of sight under a long answer, which is when the plan is a pill.
fn only_a_plan() -> Vec<Event> {
    let step = |what: &str, status: StepStatus| Step { what: what.into(), status };
    vec![
        Event::User { text: "dock it".into(), queued: false, files: Vec::new() },
        Event::Plan { steps: vec![step("Look at the code", StepStatus::Done), step("Change it", StepStatus::Doing), step("Run the tests", StepStatus::Pending)] },
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
    ]
}

/// What the head of the tray of the helpers says, as the window tells it to a script.
fn head(view: &Entity<ChatView>, cx: &App) -> Option<String> {
    view.read(cx).family_describe(cx).first().and_then(|line| line.strip_prefix("family bar: ")).map(str::to_string)
}

/// The words that the pill `Agents N` is planned with.
fn agents_words(view: &Entity<ChatView>, cx: &App) -> Option<String> {
    view.read(cx).agents_chip(cx).map(|(words, _)| words)
}

#[gpui_kit::test]
fn while_the_tray_of_one_helper_is_open_its_pill_stays_in_its_box_and_the_head_of_the_tray_names_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![done(4, "builder")]);
        let shut = frames_of(window, cx);
        assert!(shut.contains_key(AGENTS) && !shut.contains_key("chat-foot-card"), "shut, the row has the pill and no tray stands: {:?}", names_with(&shut, "chat-foot"));
        assert_eq!(agents_words(&view, cx).as_deref(), Some("Agents 1"), "the pill counts the helper");
        click_named(window, cx, AGENTS);
        let open = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), Some(AGENTS), "a press on the pill opens the tray of the agents");
        assert!(open.contains_key(AGENTS) && same(open[AGENTS], shut[AGENTS]), "the pill stays in the box it had while its tray is open: {:?} against {:?}", open.get(AGENTS), shut[AGENTS]);
        assert!(open.contains_key("chat-foot-card") && open.contains_key("chat-family-pill") && open.contains_key("chat-family-words"), "the tray stands, with its head: {:?}", names_with(&open, "chat-"));
        let words = head(&view, cx).unwrap_or_default();
        // MENDED to the new fact: the head counts workers, the word for an agent that a Thread started (`worker_word`).
        assert!(words.starts_with("1 worker started"), "the head of the tray says how many were started: {words:?}");
        // The press on the head shuts the tray, and the pill is as it was.
        click_named(window, cx, "chat-family-pill");
        let back = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), None, "a press on the head of the tray shuts it");
        assert!(back.contains_key(AGENTS) && !back.contains_key("chat-foot-card"), "shut, the pill is in the row and no tray stands: {:?}", names_with(&back, "chat-foot"));
        assert_eq!(agents_words(&view, cx).as_deref(), Some("Agents 1"), "and it says `Agents 1` again");
        assert!(same(back[AGENTS], shut[AGENTS]), "in the box it had: {:?} against {:?}", back[AGENTS], shut[AGENTS]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_pill_beside_the_agents_pill_keeps_its_box_when_the_tray_of_the_agents_opens_and_when_it_shuts(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, one_line_waits());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![done(4, "builder")]);
        let shut = frames_of(window, cx);
        assert!(shut.contains_key(AGENTS) && shut.contains_key(QUEUE), "the row has the agents' pill and the queue's: {:?}", names_with(&shut, "chat-foot"));
        click_named(window, cx, AGENTS);
        let open = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), Some(AGENTS));
        assert!(open.contains_key(AGENTS) && open.contains_key(QUEUE), "both pills are drawn while the tray is open: {:?}", names_with(&open, "chat-foot"));
        assert!(same(open[QUEUE], shut[QUEUE]), "the box of the queue's pill does not change when the tray opens: {:?} against {:?}", open[QUEUE], shut[QUEUE]);
        assert!(open.contains_key("chat-foot-row") && same(open["chat-foot-row"], shut["chat-foot-row"]), "nor does the row's: {:?} against {:?}", open.get("chat-foot-row"), shut["chat-foot-row"]);
        click_named(window, cx, "chat-family-pill");
        let back = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), None);
        assert!(same(back[QUEUE], shut[QUEUE]) && same(back[AGENTS], shut[AGENTS]), "shut again, both pills are where they were: {:?} {:?}", back.get(QUEUE), back.get(AGENTS));
    })
    .unwrap();
}

#[gpui_kit::test]
fn with_no_other_pill_the_row_stays_while_the_tray_of_the_agents_stands_and_the_tray_ends_over_the_row(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![done(4, "builder")]);
        let shut = frames_of(window, cx);
        assert!(shut.contains_key("chat-foot-row") && shut.contains_key("chat-field"), "shut, the row stands over the field: {:?}", names_with(&shut, "chat-"));
        click_named(window, cx, AGENTS);
        let open = frames_of(window, cx);
        assert!(open.contains_key("chat-foot-row") && open.contains_key(AGENTS), "the row and its pill stay while the tray stands: {:?}", names_with(&open, "chat-foot"));
        let (card, row, field) = (open["chat-foot-card"], open["chat-foot-row"], open["chat-field"]);
        assert!(card.1 + card.3 <= row.1 + 0.5, "the tray ends over the row, not on it: tray {card:?}, row {row:?}");
        assert!(same(row, shut["chat-foot-row"]) && same(field, shut["chat-field"]), "the row and the field are where they were: {row:?} {field:?} against {:?} {:?}", shut["chat-foot-row"], shut["chat-field"]);
        click_named(window, cx, "chat-family-pill");
        let back = frames_of(window, cx);
        assert!(back.contains_key("chat-foot-row") && back.contains_key(AGENTS) && !back.contains_key("chat-foot-card"), "shut, the row has its pill and no tray stands: {:?}", names_with(&back, "chat-foot"));
        assert!(same(back["chat-foot-row"], shut["chat-foot-row"]) && same(back["chat-field"], shut["chat-field"]), "in the place it had");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_pill_of_the_plan_stays_while_its_tray_is_open_and_the_pills_beside_it_stay(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, busiest_at_work());
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 900.0);
        assert!(shut.contains_key(PLAN) && shut.contains_key(AGENTS) && shut.contains_key(QUEUE), "the row has the plan, the agents and the queue: {:?}", names_with(&shut, "chat-foot"));
        click_named(window, cx, PLAN);
        let open = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).foot_open(), Some(PLAN), "a press on the pill of the plan opens its tray");
        assert!(open.contains_key("plan-strip") && open.contains_key("plan-toggle"), "the tray of the plan stands, with its head: {:?}", names_with(&open, "plan-"));
        for pill in [PLAN, AGENTS, QUEUE, "chat-foot-row"] {
            assert!(open.contains_key(pill) && same(open[pill], shut[pill]), "{pill} does not move when the tray of the plan opens: {:?} against {:?}", open.get(pill), shut[pill]);
        }
        click_named(window, cx, "plan-toggle");
        let back = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).foot_open(), None, "a press on the head of the plan shuts its tray");
        assert!(back.contains_key(PLAN) && same(back[PLAN], shut[PLAN]), "and its pill is in its box: {:?} against {:?}", back.get(PLAN), shut[PLAN]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_plan_that_is_the_only_pill_stays_in_the_row_while_its_tray_stands_over_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, only_a_plan());
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 900.0);
        assert!(shut.contains_key(PLAN) && shut.contains_key("chat-foot-row"), "the plan is a pill in the row: {:?}", names_with(&shut, "chat-foot"));
        click_named(window, cx, PLAN);
        let open = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).foot_open(), Some(PLAN));
        assert!(open.contains_key("chat-foot-row") && open.contains_key(PLAN), "the row and the pill stay while the tray of the plan stands: {:?}", names_with(&open, "chat-foot"));
        let (card, row, field) = (open["plan-strip"], open["chat-foot-row"], open["chat-field"]);
        assert!(card.1 + card.3 <= row.1 + 0.5, "the tray of the plan stands over the row: tray {card:?}, row {row:?}");
        assert!(same(field, shut["chat-field"]), "and the field is where it was: {field:?} against {:?}", shut["chat-field"]);
        click_named(window, cx, "plan-toggle");
        let back = drawn_at(window, cx, 900.0);
        assert!(back.contains_key(PLAN) && back.contains_key("chat-foot-row") && same(back[PLAN], shut[PLAN]), "shut, the row and the pill are as they were: {:?}", names_with(&back, "chat-foot"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_pill_of_the_roster_stays_while_the_roster_is_open_and_the_press_on_its_head_shuts_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, busiest_at_work());
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 900.0);
        click_named(window, cx, AGENTS);
        let open = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).foot_open(), Some(AGENTS));
        assert!(open.contains_key("chat-subagents-pill"), "the roster's head stands in the tray: {:?}", names_with(&open, "chat-"));
        for pill in [PLAN, AGENTS, QUEUE, "chat-foot-row"] {
            assert!(open.contains_key(pill) && same(open[pill], shut[pill]), "{pill} does not move when the roster opens: {:?} against {:?}", open.get(pill), shut[pill]);
        }
        click_named(window, cx, "chat-subagents-pill");
        let back = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).foot_open(), None, "a press on the head of the roster shuts the tray");
        assert!(back.contains_key(AGENTS) && same(back[AGENTS], shut[AGENTS]), "and the pill is in its box: {:?} against {:?}", back.get(AGENTS), shut[AGENTS]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_pill_of_the_queue_stays_while_its_tray_is_open_for_its_head_says_other_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, busiest_at_work());
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 900.0);
        click_named(window, cx, QUEUE);
        let open = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).foot_open(), Some(QUEUE));
        assert!(open.contains_key("chat-queued-strip"), "the tray of the queue stands: {:?}", names_with(&open, "chat-queued"));
        assert!(open.contains_key(QUEUE) && same(open[QUEUE], shut[QUEUE]), "and its pill stays where it was, lit: {:?} against {:?}", open.get(QUEUE), shut[QUEUE]);
    })
    .unwrap();
}
