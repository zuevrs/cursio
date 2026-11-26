//! The card of the agents stands with no chip of its own beside it (A1116). While the card is open the strip does not draw `Agents N`: the head of the card (`1 agent started`) is its
//! name, and a press on the head shuts it. The chips beside it stay in the boxes they had, and a strip that held nothing else is not drawn while the card stands, so that the card ends
//! on the field's top edge. The plan says the same words in the head of its card as in its chip (`Plan 3/7`) and is treated so; the queue, the programs left running and the files say
//! other words than their chips do, and their chips stay lit beside them. What is read is where the window put its named boxes, and no look is pinned. No agent runs: the window is
//! told the panes by hand.

use super::composer_and_bar::frames_of;
use super::edit_and_revert::{click_named, drawn_at};
use super::family_one_box::{near, same};
use super::foot_ask_opens::{listen, say, size_to};
use super::foot_height::busiest_at_work;
use super::*;
use crate::family::Kin;
use crate::rail::Look;

const AGENTS: &str = "chat-foot-chip-agents";
const PLAN: &str = "chat-foot-chip-plan";
const QUEUE: &str = "chat-foot-chip-queue";

/// A helper that is over and well: the head of a card that holds only it says `1 agent started`.
fn done(pane: u32, name: &str) -> Kin {
    Kin { pane, name: name.into(), look: Look::Done, said: Some("Settings page written".into()), offers: None, how: None, mark: None, held: None }
}

/// A turn at work with one message that waits: the chip `Queue 1`.
fn one_line_waits() -> Vec<Event> {
    vec![
        Event::User { text: "dock it".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
        Event::User { text: "a message that waits".into(), queued: true, files: Vec::new() },
    ]
}

/// A turn at work that has a plan of three steps and nothing else over the field: the card of the plan is out of sight under a long answer, which is when the plan is a chip.
fn only_a_plan() -> Vec<Event> {
    let step = |what: &str, status: StepStatus| Step { what: what.into(), status };
    vec![
        Event::User { text: "dock it".into(), queued: false, files: Vec::new() },
        Event::Plan { steps: vec![step("Look at the code", StepStatus::Done), step("Change it", StepStatus::Doing), step("Run the tests", StepStatus::Pending)] },
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
    ]
}

/// What the head of the card of the helpers says, as the window tells it to a script.
fn head(view: &Entity<ChatView>, cx: &App) -> Option<String> {
    view.read(cx).family_describe(cx).first().and_then(|line| line.strip_prefix("family bar: ")).map(str::to_string)
}

/// The words that the tab `Agents N` is planned with.
fn agents_words(view: &Entity<ChatView>, cx: &App) -> Option<String> {
    view.read(cx).agents_chip(cx).map(|(words, _)| words)
}

#[gpui_kit::test]
fn while_the_card_of_one_helper_is_open_the_strip_draws_no_agents_chip_and_the_head_of_the_card_names_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![done(4, "builder")]);
        let shut = frames_of(window, cx);
        assert!(shut.contains_key(AGENTS) && !shut.contains_key("chat-foot-card"), "shut, the strip has the tab and no card stands: {:?}", names_with(&shut, "chat-foot"));
        assert_eq!(agents_words(&view, cx).as_deref(), Some("Agents 1"), "the tab counts the helper");
        click_named(window, cx, AGENTS);
        let open = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), Some(AGENTS), "a press on the tab opens the card of the agents");
        assert!(!open.contains_key(AGENTS), "no node `{AGENTS}` while the card is open: {:?}", names_with(&open, "chat-"));
        assert!(open.contains_key("chat-foot-card") && open.contains_key("chat-family-pill") && open.contains_key("chat-family-words"), "the card stands, with its head: {:?}", names_with(&open, "chat-"));
        let words = head(&view, cx).unwrap_or_default();
        assert!(words.starts_with("1 agent started"), "the head of the card says how many were started: {words:?}");
        // The press on the head shuts the card, and the tab is back with its words.
        click_named(window, cx, "chat-family-pill");
        let back = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), None, "a press on the head of the card shuts it");
        assert!(back.contains_key(AGENTS) && !back.contains_key("chat-foot-card"), "shut, the tab is back and no card stands: {:?}", names_with(&back, "chat-foot"));
        assert_eq!(agents_words(&view, cx).as_deref(), Some("Agents 1"), "and it says `Agents 1` again");
        assert!(same(back[AGENTS], shut[AGENTS]), "in the box it had: {:?} against {:?}", back[AGENTS], shut[AGENTS]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_chip_beside_the_agents_chip_keeps_its_box_when_the_card_of_the_agents_opens_and_when_it_shuts(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, one_line_waits());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![done(4, "builder")]);
        let shut = frames_of(window, cx);
        assert!(shut.contains_key(AGENTS) && shut.contains_key(QUEUE), "the strip has the tab and the queue's chip: {:?}", names_with(&shut, "chat-foot"));
        click_named(window, cx, AGENTS);
        let open = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), Some(AGENTS));
        assert!(!open.contains_key(AGENTS) && open.contains_key(QUEUE), "the tab is not drawn and the queue's chip is: {:?}", names_with(&open, "chat-foot"));
        assert!(same(open[QUEUE], shut[QUEUE]), "the box of the queue's chip does not change when the card opens: {:?} against {:?}", open[QUEUE], shut[QUEUE]);
        assert!(open.contains_key("chat-foot-row") && same(open["chat-foot-row"], shut["chat-foot-row"]), "nor does the strip's: {:?} against {:?}", open.get("chat-foot-row"), shut["chat-foot-row"]);
        click_named(window, cx, "chat-family-pill");
        let back = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), None);
        assert!(same(back[QUEUE], shut[QUEUE]) && same(back[AGENTS], shut[AGENTS]), "shut again, both chips are where they were: {:?} {:?}", back.get(QUEUE), back.get(AGENTS));
    })
    .unwrap();
}

#[gpui_kit::test]
fn with_no_other_chip_the_strip_is_not_drawn_while_the_card_of_the_agents_stands_and_the_card_ends_on_the_fields_top_edge(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![done(4, "builder")]);
        let shut = frames_of(window, cx);
        assert!(shut.contains_key("chat-foot-row") && shut.contains_key("chat-field"), "shut, the strip stands on the field: {:?}", names_with(&shut, "chat-"));
        click_named(window, cx, AGENTS);
        let open = frames_of(window, cx);
        assert!(!open.contains_key("chat-foot-row") && !open.contains_key(AGENTS), "no strip and no chip while the card stands: {:?}", names_with(&open, "chat-foot"));
        let (card, field) = (open["chat-foot-card"], open["chat-field"]);
        assert!(near(card.1 + card.3, field.1), "the foot of the card is the field's top edge: card {card:?}, field {field:?}");
        assert!(same(field, shut["chat-field"]), "the field is where it was: {field:?} against {:?}", shut["chat-field"]);
        click_named(window, cx, "chat-family-pill");
        let back = frames_of(window, cx);
        assert!(back.contains_key("chat-foot-row") && back.contains_key(AGENTS) && !back.contains_key("chat-foot-card"), "shut, the strip is drawn again: {:?}", names_with(&back, "chat-foot"));
        assert!(same(back["chat-foot-row"], shut["chat-foot-row"]) && same(back["chat-field"], shut["chat-field"]), "in the place it had");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chip_of_the_plan_stands_aside_while_its_card_is_open_and_the_chips_beside_it_stay(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, busiest_at_work());
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 900.0);
        assert!(shut.contains_key(PLAN) && shut.contains_key(AGENTS) && shut.contains_key(QUEUE), "the strip has the plan, the agents and the queue: {:?}", names_with(&shut, "chat-foot"));
        click_named(window, cx, PLAN);
        let open = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).foot_open(), Some(PLAN), "a press on the chip of the plan opens its card");
        assert!(!open.contains_key(PLAN), "no node `{PLAN}` while its card is open: {:?}", names_with(&open, "chat-foot"));
        assert!(open.contains_key("plan-strip") && open.contains_key("plan-toggle"), "the card of the plan stands, with its head: {:?}", names_with(&open, "plan-"));
        for chip in [AGENTS, QUEUE, "chat-foot-row"] {
            assert!(open.contains_key(chip) && same(open[chip], shut[chip]), "{chip} does not move when the card of the plan opens: {:?} against {:?}", open.get(chip), shut[chip]);
        }
        click_named(window, cx, "plan-toggle");
        let back = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).foot_open(), None, "a press on the head of the plan shuts its card");
        assert!(back.contains_key(PLAN) && same(back[PLAN], shut[PLAN]), "and its chip is back in its box: {:?} against {:?}", back.get(PLAN), shut[PLAN]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_plan_that_is_the_only_chip_leaves_no_strip_while_its_card_stands(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, only_a_plan());
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 900.0);
        assert!(shut.contains_key(PLAN) && shut.contains_key("chat-foot-row"), "the plan is a chip in the strip: {:?}", names_with(&shut, "chat-foot"));
        click_named(window, cx, PLAN);
        let open = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).foot_open(), Some(PLAN));
        assert!(!open.contains_key("chat-foot-row") && !open.contains_key(PLAN), "no strip and no chip while the card of the plan stands: {:?}", names_with(&open, "chat-foot"));
        let (card, field) = (open["plan-strip"], open["chat-field"]);
        assert!(card.1 + card.3 <= field.1 + 0.5, "the card of the plan stands over the field: card {card:?}, field {field:?}");
        assert!(same(field, shut["chat-field"]), "and the field is where it was: {field:?} against {:?}", shut["chat-field"]);
        click_named(window, cx, "plan-toggle");
        let back = drawn_at(window, cx, 900.0);
        assert!(back.contains_key(PLAN) && back.contains_key("chat-foot-row") && same(back[PLAN], shut[PLAN]), "shut, the strip and the chip are back: {:?}", names_with(&back, "chat-foot"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chip_of_the_roster_stands_aside_while_the_roster_is_open_and_the_press_on_its_head_shuts_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, busiest_at_work());
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 900.0);
        click_named(window, cx, AGENTS);
        let open = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).foot_open(), Some(AGENTS));
        assert!(!open.contains_key(AGENTS) && open.contains_key("chat-subagents-pill"), "the roster's head stands and its chip does not: {:?}", names_with(&open, "chat-"));
        for chip in [PLAN, QUEUE, "chat-foot-row"] {
            assert!(open.contains_key(chip) && same(open[chip], shut[chip]), "{chip} does not move when the roster opens: {:?} against {:?}", open.get(chip), shut[chip]);
        }
        click_named(window, cx, "chat-subagents-pill");
        let back = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).foot_open(), None, "a press on the head of the roster shuts the card");
        assert!(back.contains_key(AGENTS) && same(back[AGENTS], shut[AGENTS]), "and the chip is back in its box: {:?} against {:?}", back.get(AGENTS), shut[AGENTS]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chip_of_the_queue_stays_while_its_card_is_open_for_its_head_says_other_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, busiest_at_work());
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 900.0);
        click_named(window, cx, QUEUE);
        let open = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).foot_open(), Some(QUEUE));
        assert!(open.contains_key("chat-queued-strip"), "the card of the queue stands: {:?}", names_with(&open, "chat-queued"));
        assert!(open.contains_key(QUEUE) && same(open[QUEUE], shut[QUEUE]), "and its chip stays where it was, lit: {:?} against {:?}", open.get(QUEUE), shut[QUEUE]);
    })
    .unwrap();
}
