//! A plugin that stops being what was asked while a line of it is out in a Thread (`plugin_acts.rs`, `withdraw_plugin_acts`, which the window calls when it learns that the plugin was turned off, taken away
//! or changed): the asking that waits and the card that stands for it are put away at once with one quiet line, and an answer that comes after finds nobody; the words that nobody sent and the rewrite that
//! Undo can take back are left as they were, a Cancel that comes after finds nothing to cancel, and a line that is picked again is an asking of its own. No plugin runs here: the answers are made by hand,
//! which is all that the Thread ever sees of one.

use super::format_keys::{say, selected_words, undo, words};
use super::plugin_acts::{Heard, describe, draw, hear, message_line, quiet_notes, rewrite_line, say_yes, window};
use super::*;
use crate::plugin_host::actions::{OnDraft, OnMessage, Target};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

type Opened = (WindowGuard, AnyWindowHandle, Entity<ChatView>, Rc<RefCell<Heard>>);

/// A window over three turns with the keyboard in the field, which holds `text` with `selected` of it selected. Two lines are offered: the one for the answers of the agent (the plugin `planner`) and the one
/// for the draft (`notes`).
fn draft_window(cx: &mut TestAppContext, text: &str, selected: Range<usize>) -> Opened {
    let on = Rc::new(Cell::new(true));
    let (guard, handle, view, heard) = window(cx, &on, Target::NewThread);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        say(&view, text, selected, window, cx);
    })
    .unwrap();
    (guard, handle, view, heard)
}

/// The draft `my notes`, with the caret at its end.
fn notes_window(cx: &mut TestAppContext) -> Opened {
    draft_window(cx, "my notes", 8..8)
}

/// A line is picked as a hand does it: the answer of the agent (the plugin `planner`) or the whole draft (the plugin `notes`). The ticket that the window was told is what the plugin's answer must bear.
fn pick(cx: &mut TestAppContext, view: &Entity<ChatView>, heard: &Rc<RefCell<Heard>>, plugin: &str) -> u64 {
    let before = heard.borrow().asked.len();
    cx.update(|cx| {
        view.update(cx, |view, cx| match plugin {
            "planner" => view.begin_message_act(&message_line(OnMessage::Message), 4, None, cx),
            _ => view.begin_draft_act(&rewrite_line(OnDraft::Draft), cx),
        })
    });
    let heard = heard.borrow();
    assert_eq!(heard.asked.len(), before + 1, "the Thread asked the window for the line of {plugin}");
    heard.asked[before].ticket
}

/// The window tells the Thread that these plugins are not what they were (`Workspace::plugin_acts_follow`). Whether anything was put away.
fn withdraw(cx: &mut TestAppContext, view: &Entity<ChatView>, plugins: &[&str]) -> bool {
    let named: Vec<String> = plugins.iter().map(|plugin| plugin.to_string()).collect();
    cx.update(|cx| view.update(cx, |view, cx| view.withdraw_plugin_acts(&named, cx)))
}

/// The selected words of the draft are asked for as a hand does it (the plugin `notes`), and what the Thread asked of the window comes back.
fn ask_selected(cx: &mut TestAppContext, view: &Entity<ChatView>, heard: &Rc<RefCell<Heard>>) -> ActAsk {
    cx.update(|cx| view.update(cx, |view, cx| view.begin_draft_act(&rewrite_line(OnDraft::Selection), cx)));
    heard.borrow().asked.last().expect("the Thread asked the window").clone()
}

/// The words `swer` that are selected in the answer of the agent are asked for (the plugin `planner`), and what the Thread asked of the window comes back.
fn ask_in_answer(cx: &mut TestAppContext, view: &Entity<ChatView>, heard: &Rc<RefCell<Heard>>) -> ActAsk {
    cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Selection), 4, Some("swer".to_string()), cx)));
    heard.borrow().asked.last().expect("the Thread asked the window").clone()
}

/// The words of the field and the words that are selected in it.
fn field_now(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (String, String) {
    (words(view, cx), cx.update(|cx| selected_words(view, cx)))
}

/// Whether the main button of a card is drawn in the frame that is drawn now.
fn yes_is_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    draw(cx, handle);
    crate::probe::centre("chat-plugin-act-go").is_some()
}

#[gpui_kit::test]
fn the_asking_of_a_plugin_that_goes_is_put_away_at_once_and_its_late_answer_and_its_clock_find_nobody(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-asking");
    let (_guard, handle, view, heard) = notes_window(cx);
    for plugin in ["planner", "notes"] {
        let ticket = pick(cx, &view, &heard, plugin);
        let state = describe(cx, &view);
        assert!(state.len() == 1 && state[0].starts_with("plugin act waiting"), "{plugin}: the asking waits: {state:?}");
        assert!(!withdraw(cx, &view, &["another"]), "{plugin}: a plugin that was not asked takes nothing away");
        assert_eq!(describe(cx, &view), state, "{plugin}: and the asking waits as it did");
        assert!(withdraw(cx, &view, &["another", plugin]), "{plugin}: the plugin went, so its asking was put away");
        assert!(describe(cx, &view).is_empty(), "{plugin}: nothing waits now");
        assert!(!hear(cx, &view, ticket, Ok(json!("a card that must not stand"))), "{plugin}: the answer that comes after finds nobody");
        draw(cx, handle);
        assert!(describe(cx, &view).is_empty(), "{plugin}: and makes no card");
        assert!(!withdraw(cx, &view, &[plugin]), "{plugin}: there is nothing left to put away");
        assert_eq!(words(&view, cx), "my notes", "{plugin}: what was written is as it was");
    }
    assert!(quiet_notes(cx, &view).iter().any(|note| note.contains("not on any more")), "{:?}", quiet_notes(cx, &view));

    // The clock of the asking went with it: nothing is said of a plugin that was slow.
    cx.executor().advance_clock(super::super::plugin_acts::ANSWER_WITHIN + Duration::from_secs(1));
    cx.run_until_parked();
    assert!(quiet_notes(cx, &view).iter().all(|note| !note.contains("took too long")), "{:?}", quiet_notes(cx, &view));
    assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty(), "nothing was made and nothing was sent");
}

#[gpui_kit::test]
fn the_card_of_a_plugin_that_goes_is_taken_down_with_its_buttons_and_the_rewrite_before_it_can_still_be_taken_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-card");
    let (_guard, handle, view, heard) = notes_window(cx);

    // A rewrite was written, so that Undo has a step to take back.
    let ticket = pick(cx, &view, &heard, "notes");
    assert!(hear(cx, &view, ticket, Ok(json!("FIRST"))));
    draw(cx, handle);
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "FIRST");

    for (plugin, made) in [("notes", "SECOND"), ("planner", "Task: do it")] {
        let ticket = pick(cx, &view, &heard, plugin);
        assert!(hear(cx, &view, ticket, Ok(json!(made))), "{plugin}: the answer is this Thread's");
        assert!(yes_is_drawn(cx, handle), "{plugin}: the card stands with its button");
        assert_eq!(describe(cx, &view).len(), 2, "{plugin}: the card, and the rewrite that can be taken back");

        assert!(withdraw(cx, &view, &[plugin]), "{plugin}: the plugin went, so its card was taken down");
        assert!(!yes_is_drawn(cx, handle), "{plugin}: there is no button left to say yes to");
        let state = describe(cx, &view);
        assert!(state.len() == 1 && state[0].starts_with("plugin act changed"), "{plugin}: only the Undo of the rewrite before it stands: {state:?}");
        assert!(crate::probe::centre("chat-plugin-act-undo").is_some(), "{plugin}: and its button is drawn");
        assert_eq!(words(&view, cx), "FIRST", "{plugin}: nothing was written");
        assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty(), "{plugin}: nothing was made and nothing was sent");
        assert!(!hear(cx, &view, ticket, Ok(json!("again"))), "{plugin}: its answer is spent");
    }
    undo(cx, handle);
    assert_eq!(words(&view, cx), "my notes", "one Undo takes back the rewrite that was made before the plugin went");
}

#[gpui_kit::test]
fn a_line_that_was_put_away_is_an_asking_of_its_own_when_it_is_picked_again_and_only_that_answer_is_heard(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-again");
    let (_guard, handle, view, heard) = notes_window(cx);
    let first = pick(cx, &view, &heard, "planner");
    assert!(withdraw(cx, &view, &["planner"]));
    let second = pick(cx, &view, &heard, "planner");
    assert_ne!(first, second, "the line is asked afresh, under a ticket of its own");
    assert!(!hear(cx, &view, first, Ok(json!("Task: old"))), "the answer of the old asking is nobody's, though another asking waits now");
    assert_eq!(describe(cx, &view).len(), 1, "and the new asking still waits");
    assert!(hear(cx, &view, second, Ok(json!("Task: new"))));
    draw(cx, handle);
    say_yes(cx, handle);
    assert_eq!(heard.borrow().new_threads, ["Task: new"], "what the plugin made after it was back goes where the line says, once");
    assert!(said_so().is_empty(), "and nothing was sent");
}

#[gpui_kit::test]
fn a_cancel_that_comes_after_the_plugin_went_finds_nothing_and_one_before_it_leaves_nothing_to_say(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-cancel");
    let (_guard, handle, view, heard) = notes_window(cx);
    let cancel = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.cancel_plugin_act(window, cx))).unwrap();

    // The person cancels the preview, and then the plugin goes: nothing stands for it, so nothing is put away and nothing is said.
    let ticket = pick(cx, &view, &heard, "planner");
    assert!(hear(cx, &view, ticket, Ok(json!("Task: first"))));
    draw(cx, handle);
    assert!(cancel(cx), "the card was given up");
    assert!(!withdraw(cx, &view, &["planner"]), "nothing stands for the plugin that went");
    assert!(quiet_notes(cx, &view).iter().all(|note| !note.contains("not on any more")), "nothing is said: {:?}", quiet_notes(cx, &view));
    assert!(!hear(cx, &view, ticket, Ok(json!("Task: again"))), "and the answer that comes after finds nobody");

    // The plugin goes while the card stands, and the Cancel that was drawn with it finds nothing to cancel.
    let ticket = pick(cx, &view, &heard, "planner");
    assert!(hear(cx, &view, ticket, Ok(json!("Task: second"))));
    draw(cx, handle);
    assert!(withdraw(cx, &view, &["planner"]));
    assert!(!cancel(cx), "no card and no asking are left to cancel");
    assert_eq!(words(&view, cx), "my notes", "the words that nobody sent are as they were");
    assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty(), "nothing was made and nothing was sent");
}

#[gpui_kit::test]
fn a_selection_that_is_asked_for_goes_with_its_preview_when_the_plugin_goes_and_the_words_stay_selected_and_are_asked_afresh(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-selection");
    let (_guard, handle, view, heard) = draft_window(cx, "alpha beta gamma", 6..10);
    let kept = ("alpha beta gamma".to_string(), "beta".to_string());

    // The selected words of the draft are asked for and the plugin has not answered: the asking goes, and the words and their selection are as they were.
    let ask = ask_selected(cx, &view, &heard);
    assert_eq!(ask.argument["text"], "beta", "only the selected words are given");
    assert!(withdraw(cx, &view, &["notes"]), "the plugin went, so the asking was put away");
    assert!(describe(cx, &view).is_empty());
    assert!(!hear(cx, &view, ask.ticket, Ok(json!("BETA!"))), "the answer that comes after finds nobody");
    assert_eq!(field_now(cx, &view), kept);

    // The preview of what the plugin made of them stands, and goes with the plugin: no button is left to say yes to, and nothing was written.
    let ask = ask_selected(cx, &view, &heard);
    assert!(hear(cx, &view, ask.ticket, Ok(json!("BETA!"))));
    assert!(yes_is_drawn(cx, handle), "the preview stands with its button");
    assert!(withdraw(cx, &view, &["notes"]));
    assert!(!yes_is_drawn(cx, handle), "no button is left");
    assert!(describe(cx, &view).is_empty());
    assert_eq!(field_now(cx, &view), kept, "the words were not written over, and they are still selected");

    // The words that are selected in an answer of the agent, with the plugin of that line: the same, and nothing is made in a new Thread.
    let ask = ask_in_answer(cx, &view, &heard);
    assert_eq!(ask.argument["text"], "swer", "the words that were selected and not the message that they are in");
    assert!(withdraw(cx, &view, &["planner"]));
    assert!(describe(cx, &view).is_empty());
    assert!(!hear(cx, &view, ask.ticket, Ok(json!("Task: late"))));
    let ask = ask_in_answer(cx, &view, &heard);
    assert!(hear(cx, &view, ask.ticket, Ok(json!("Task: do it"))));
    assert!(yes_is_drawn(cx, handle), "the preview of the new Thread stands with its button");
    assert!(withdraw(cx, &view, &["planner"]));
    assert!(!yes_is_drawn(cx, handle));
    assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty(), "nothing was made and nothing was sent");
    assert_eq!(field_now(cx, &view), kept);

    // The plugin is back: the same selected words are asked for afresh, and what it makes is written once and taken back by one Undo.
    let ask = ask_selected(cx, &view, &heard);
    assert!(hear(cx, &view, ask.ticket, Ok(json!("BETA!"))));
    draw(cx, handle);
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "alpha BETA! gamma", "only the selected words were replaced");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "alpha beta gamma");
    assert!(said_so().is_empty(), "nothing was sent");
}
