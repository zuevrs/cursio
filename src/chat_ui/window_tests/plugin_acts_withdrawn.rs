//! A plugin that stops being what was asked while a line of it is out in a Thread (`plugin_acts.rs`, `withdraw_plugin_acts`, which the window calls when it learns that the plugin was turned off, taken away
//! or changed): the asking that waits and the card that stands for it are put away at once with one quiet line, and an answer that comes after finds nobody; the words that nobody sent and the rewrite that
//! Undo can take back are left as they were, a Cancel that comes after finds nothing to cancel, and a line that is picked again is an asking of its own. Where two plugins have a line out in one Thread,
//! the one that goes takes only its own: the asking or the card of the other, its yes and the rewrite that Undo can take back are whole, an asking that a newer line took the place of is not heard again
//! for the going of either, and the Thread's own question (a permission that the agent asks) keeps the place over the field through all of it, and gives it back to the card of the plugin that stayed.
//! What goes along with the draft (the chip in its words, a quote, a file) and what Cursio itself said (a red note) are the person's and the window's, not the plugin's: the last two tests give the plugin up
//! and its answer comes late, while all of them stand, and none is touched. In the last, the selection of the words moves as well, and the Thread says one thing: the going of the plugin
//! where it went before its answer came, and the move of the selection where the answer came first.
//! No plugin runs here: the answers are made by hand, which is all that the Thread ever sees of one.

use super::format_keys::{say, select, selected_words, undo, words};
use super::plugin_acts::{Heard, chips, describe, draw, hear, message_line, quiet_notes, rewrite_line, say_yes, window};
use super::plugin_acts_late::{ask_for, attached, cite_by_the_bar, kinds, marks, put_on, put_on_a_terminal_quote, put_the_chip_in};
use super::*;
use crate::plugin_action::bind::Stale;
use crate::plugin_host::actions::{OnDraft, OnMessage, Target};
use crate::plugin_message::Role;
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

/// The window's side with each plugin turned on and off apart, as the server's list tells them (the stand-in of `plugin_acts` has one switch for both): `planner` offers the line for the answers of the agent
/// and `notes` the rewrite of the draft.
fn apart(planner: Rc<Cell<bool>>, notes: Rc<Cell<bool>>) -> impl Fn(&App, ActWhat) -> Vec<ActLine> + 'static {
    move |_, what| match what {
        ActWhat::Message(on, Role::Agent) if planner.get() => vec![message_line(on)],
        ActWhat::Draft(on) if notes.get() => vec![rewrite_line(on)],
        _ => Vec::new(),
    }
}

/// Each plugin is turned on and off apart from now on. The Thread asks the window for the lines at each menu and at each yes, so a plugin that is switched off is not offered then. The switches of `planner` and of `notes`.
fn switches(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<Cell<bool>>, Rc<Cell<bool>>) {
    let (planner, notes) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(true)));
    let source = apart(planner.clone(), notes.clone());
    cx.update(|cx| view.update(cx, |view, _| view.set_action_source(Rc::new(source))));
    (planner, notes)
}

/// The agent asks leave to run a command, with the three answers that a permission has: the Thread's own question, which is asked of the person before anything that a plugin made.
fn leave_to_run(id: u64) -> Event {
    Event::Ask {
        id,
        what: AskKind::Permission,
        title: "cargo".into(),
        details: vec![crate::chat::Detail::Output("$ cargo test".into())],
        offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
        shape: chat::Shape::default(),
    }
}

/// What the program of the Thread tells it (the agent asks; or the question is answered somewhere else, the Board or the rail), and the Thread follows it as it does after each word of the program.
fn program_says(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, told: Vec<Event>) {
    let terminal = cx.update(|cx| view.read(cx).terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&told, cx)));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
    cx.run_until_parked();
}

/// Whether the Thread's question `id` waits for its answer, and whether the first answer of its card is drawn in the frame that is drawn now.
fn question_stands(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, id: u64) -> (bool, bool) {
    let waits = cx.update(|cx| view.read(cx).ask_now(cx).is_some());
    // The card of a question that has just come takes a few frames to stand where it stands.
    draw(cx, handle);
    draw(cx, handle);
    (waits, crate::probe::centre(&format!("chat-ask-{id}-0")).is_some())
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

#[gpui_kit::test]
fn the_going_of_one_plugin_leaves_what_another_has_out_whole_with_its_yes_and_the_rewrite_before_it_taken_back_by_one_undo(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-other");
    let (_guard, handle, view, heard) = notes_window(cx);
    let (planner_on, notes_on) = switches(cx, &view);

    // `notes` rewrote the draft, so that Undo has a step to take back.
    let ticket = pick(cx, &view, &heard, "notes");
    assert!(hear(cx, &view, ticket, Ok(json!("FIRST"))));
    draw(cx, handle);
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "FIRST");

    // `planner` made a card of the answer of the agent, and then `notes` goes: the card is not its to take down, and the yes is still the person's to say.
    let ticket = pick(cx, &view, &heard, "planner");
    assert!(hear(cx, &view, ticket, Ok(json!("Task: do it"))));
    assert!(yes_is_drawn(cx, handle), "the card stands with its button");
    let standing = describe(cx, &view);
    assert_eq!(standing.len(), 2, "the card, and the rewrite that can be taken back: {standing:?}");
    notes_on.set(false);
    assert!(!withdraw(cx, &view, &["notes"]), "nothing of the plugin that went is out but a rewrite, which stays");
    assert_eq!(describe(cx, &view), standing, "the card of the other plugin and the way back are as they were");
    assert!(yes_is_drawn(cx, handle), "and the button is still drawn");
    assert!(quiet_notes(cx, &view).iter().all(|note| !note.contains("not on any more")), "nothing is said of a card that stands: {:?}", quiet_notes(cx, &view));
    assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty(), "nothing is made before the yes");
    say_yes(cx, handle);
    assert_eq!(heard.borrow().new_threads, ["Task: do it"], "the words go where the line says, once, though the other plugin is gone");
    assert!(said_so().is_empty(), "and nothing is sent");
    let state = describe(cx, &view);
    assert!(state.len() == 1 && state[0].starts_with("plugin act changed"), "the card is gone and the way back is still there: {state:?}");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "my notes", "one Undo takes back the rewrite of the plugin that went");

    // The same the other way: `notes` made a card of the draft and `planner` goes. The yes writes the rewrite once, and one Undo takes it back.
    notes_on.set(true);
    planner_on.set(false);
    let ticket = pick(cx, &view, &heard, "notes");
    assert!(hear(cx, &view, ticket, Ok(json!("SECOND"))));
    assert!(yes_is_drawn(cx, handle), "the card stands with its button");
    let standing = describe(cx, &view);
    assert!(!withdraw(cx, &view, &["planner"]), "nothing of the plugin that went is out");
    assert_eq!(describe(cx, &view), standing, "the card is as it was");
    assert!(yes_is_drawn(cx, handle), "and its button is still drawn");
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "SECOND", "only the draft was written, and once");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "my notes");
    assert_eq!(heard.borrow().new_threads, ["Task: do it"], "and nothing more was made in a new Thread");
    assert!(said_so().is_empty());
}

#[gpui_kit::test]
fn an_asking_that_a_newer_line_took_the_place_of_is_nobodys_whichever_plugin_goes_and_both_going_at_once_put_away_what_stands(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-newer");
    let (_guard, handle, view, heard) = notes_window(cx);
    let made = |plugin: &str| if plugin == "notes" { "MY NOTES" } else { "Task: do it" };
    for (round, (older, newer)) in [("planner", "notes"), ("notes", "planner")].into_iter().enumerate() {
        // A line of one plugin is asked, and then a line of the other: the Thread waits for one answer, the newer.
        let old = pick(cx, &view, &heard, older);
        let new = pick(cx, &view, &heard, newer);
        assert_ne!(old, new, "{newer}: the line is asked under a ticket of its own");
        let waiting = describe(cx, &view);
        assert!(waiting.len() == 1 && waiting[0].starts_with("plugin act waiting") && waiting[0].contains(&format!("plugin={newer} ")), "{newer}: only its asking waits: {waiting:?}");
        assert!(!withdraw(cx, &view, &[older]), "{older}: its asking was put in the place of, so nothing of it is out");
        assert_eq!(describe(cx, &view), waiting, "{newer}: the asking that waits is as it was");
        assert!(!hear(cx, &view, old, Ok(json!("a card that must not stand"))), "{older}: the answer of the asking that was put in the place of finds nobody");
        assert_eq!(describe(cx, &view), waiting, "{newer}: and the asking still waits for its own answer");

        // The newer answers, and its card is not taken down for the going of the other plugin.
        assert!(hear(cx, &view, new, Ok(json!(made(newer)))), "{newer}: its answer is this Thread's");
        assert!(yes_is_drawn(cx, handle), "{newer}: the card stands with its button");
        assert!(!withdraw(cx, &view, &[older]), "{newer}: the card is not taken down for the going of {older}");
        assert!(yes_is_drawn(cx, handle), "{newer}: and its button is still drawn");

        // Both go in one update: what stands is put away with one quiet line, and every answer that is still out finds nobody.
        assert!(withdraw(cx, &view, &[older, "another", newer]), "{newer}: both went at once, so what stood was put away");
        assert!(describe(cx, &view).is_empty(), "{newer}: nothing stands");
        assert!(!yes_is_drawn(cx, handle), "{newer}: and no button is left to say yes to");
        assert!(!hear(cx, &view, new, Ok(json!("again"))), "{newer}: its answer is spent");
        assert!(!hear(cx, &view, old, Ok(json!("again"))), "{older}: so is the answer of the asking that was put in the place of");
        if round == 0 {
            let said = quiet_notes(cx, &view).iter().filter(|note| note.contains("not on any more")).count();
            assert_eq!(said, 1, "one quiet line says that the plugins went, however many did");
        }
        assert_eq!(words(&view, cx), "my notes", "{newer}: the words that nobody sent are as they were");
    }
    assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty(), "nothing was made and nothing was sent");
}

#[gpui_kit::test]
fn the_question_of_the_agent_keeps_the_place_over_the_field_through_the_going_of_a_plugin_and_gives_it_back_to_the_card_of_the_one_that_stayed(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-question");
    let (_guard, handle, view, heard) = notes_window(cx);
    let (planner_on, notes_on) = switches(cx, &view);

    // `planner` made a card, and the agent asks leave to run a command: the question is what stands over the field, and the card is kept for after it.
    let ticket = pick(cx, &view, &heard, "planner");
    assert!(hear(cx, &view, ticket, Ok(json!("Task: do it"))));
    assert!(yes_is_drawn(cx, handle), "the card stands with its button");
    program_says(cx, handle, &view, vec![leave_to_run(5)]);
    assert_eq!(question_stands(cx, handle, &view, 5), (true, true), "the question waits, and its card is drawn");
    assert!(!yes_is_drawn(cx, handle), "the card of the plugin gives the place to the question");
    let kept = describe(cx, &view);
    assert!(kept.len() == 1 && kept[0].starts_with("plugin act card"), "but it is kept for after it: {kept:?}");

    // `notes` goes while the question waits. It had nothing out, so the card is as it was, and the question is still the one that is drawn.
    notes_on.set(false);
    assert!(!withdraw(cx, &view, &["notes"]), "nothing of the plugin that went is out");
    assert_eq!(describe(cx, &view), kept, "the card is as it was");
    assert_eq!(question_stands(cx, handle, &view, 5), (true, true), "and so is the question");
    assert!(!yes_is_drawn(cx, handle), "the card still waits for it");

    // The question is answered somewhere else (the Board, the rail), and the card of the plugin that stayed is back whole: one yes, and the words go once.
    program_says(cx, handle, &view, vec![Event::Answered { id: 5, label: Some("Allow once".into()), ok: true }]);
    assert!(!question_stands(cx, handle, &view, 5).0, "nothing waits for an answer now");
    assert!(yes_is_drawn(cx, handle), "the card is back over the field");
    say_yes(cx, handle);
    assert_eq!(heard.borrow().new_threads, ["Task: do it"], "the words go where the line says, once");
    assert!(said_so().is_empty(), "and nothing is sent to the agent: the person does that");

    // Another card, and now its plugin goes while a second question waits: the card is put away with one quiet line, the question is whole, and no card comes back after it.
    notes_on.set(true);
    let ticket = pick(cx, &view, &heard, "planner");
    assert!(hear(cx, &view, ticket, Ok(json!("Task: two"))));
    program_says(cx, handle, &view, vec![leave_to_run(6)]);
    assert_eq!(question_stands(cx, handle, &view, 6), (true, true), "the second question waits, and its card is drawn");
    planner_on.set(false);
    assert!(withdraw(cx, &view, &["planner"]), "the card of the plugin that went is put away though it is out of sight");
    assert!(describe(cx, &view).is_empty(), "nothing of it stands");
    assert!(quiet_notes(cx, &view).iter().any(|note| note.contains("not on any more")), "{:?}", quiet_notes(cx, &view));
    assert_eq!(question_stands(cx, handle, &view, 6), (true, true), "the question is as it was");
    program_says(cx, handle, &view, vec![Event::Answered { id: 6, label: Some("Allow once".into()), ok: true }]);
    assert!(!yes_is_drawn(cx, handle), "no card comes back after the question: its plugin is gone");
    assert!(!hear(cx, &view, ticket, Ok(json!("Task: late"))), "and its late answer finds nobody");
    assert_eq!(heard.borrow().new_threads, ["Task: do it"], "only the card that was said yes to went anywhere");

    // The answer of a plugin that comes while a question waits is the Thread's too: its card is kept under the question and stands after it.
    planner_on.set(true);
    let ticket = pick(cx, &view, &heard, "planner");
    program_says(cx, handle, &view, vec![leave_to_run(7)]);
    assert_eq!(question_stands(cx, handle, &view, 7), (true, true), "the third question waits, and its card is drawn");
    let waiting = describe(cx, &view);
    assert!(waiting.len() == 1 && waiting[0].starts_with("plugin act waiting"), "the asking waits under the question: {waiting:?}");
    assert!(hear(cx, &view, ticket, Ok(json!("Task: three"))), "the answer is this Thread's");
    assert!(!yes_is_drawn(cx, handle), "its card waits for the question to be answered");
    program_says(cx, handle, &view, vec![Event::Answered { id: 7, label: Some("Allow once".into()), ok: true }]);
    assert!(yes_is_drawn(cx, handle), "the card comes over the field when the question is answered");
    say_yes(cx, handle);
    assert_eq!(heard.borrow().new_threads, ["Task: do it", "Task: three"], "and its words go once");
    assert!(said_so().is_empty(), "nothing was sent to the agent in all of it");
}

/// The red notes of the Thread, in the order that they stand: what Cursio itself says went wrong, which no plugin writes, moves or takes away.
fn warnings(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| {
        let terminal = view.read(cx).terminal.clone();
        let log = terminal.read(cx);
        log.chat().expect("a conversation").items.iter().filter_map(|item| if let Item::Note { text, bad: true } = item { Some(text.clone()) } else { None }).collect()
    })
}

/// Cancel (or Escape) on the card or the asking, as it reaches the Thread. Whether it found one.
fn cancel_act(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.cancel_plugin_act(window, cx))).unwrap()
}

#[gpui_kit::test]
fn a_plugin_that_goes_after_a_cancel_leaves_the_draft_its_chip_the_quotes_the_files_and_the_red_notes_whole_and_the_other_plugin_still_works(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-held");
    let (_guard, handle, view, heard) = draft_window(cx, "see @REA and so on", 0..0);
    put_the_chip_in(cx, handle, &view);
    let (_planner_on, notes_on) = switches(cx, &view);
    put_on(cx, &view, "withdrawn-held-first.txt");
    cite_by_the_bar(cx, handle, &view, "Answer 0.");
    put_on_a_terminal_quote(cx, &view, "alpha\nbeta");
    put_on(cx, &view, "withdrawn-held-second.txt");
    // Cursio itself says that something went wrong: the words are the window's own.
    program_says(cx, handle, &view, vec![Event::Note { text: "Could not save the file".into(), bad: true }]);

    // All that is the person's or the window's: the words and the chip in them, the quotes and the files that go along, and the red note.
    let held = |cx: &mut TestAppContext| (words(&view, cx), chips(cx, &view), attached(cx, &view), kinds(cx, &view), warnings(cx, &view));
    let at_first = held(cx);
    assert_eq!(at_first.1.len(), 1, "the draft holds one chip: {:?}", at_first.1);
    assert_eq!(at_first.3, [None, Some(context::Kind::Citation), Some(context::Kind::Excerpt), None], "two files and two quotes go along");
    assert_eq!(at_first.4, ["Could not save the file"], "the note is the window's");

    // The plugin `notes` is asked for the whole draft and the person gives it up. The plugin goes after that, so nothing stands for it: nothing is put away and nothing is said.
    let ask = ask_for(cx, &view, &heard, OnDraft::Draft);
    let mark = marks(&ask).remove(0);
    assert!(cancel_act(cx, handle, &view), "the asking was given up");
    assert!(describe(cx, &view).is_empty(), "nothing waits");
    notes_on.set(false);
    assert!(!withdraw(cx, &view, &["notes"]), "nothing of the plugin that went is out");
    assert!(quiet_notes(cx, &view).iter().all(|note| !note.contains("not on any more")), "nothing is said: {:?}", quiet_notes(cx, &view));

    // What it made comes late, whole, with the mark that its answer needs: nobody waits for it.
    let late = json!({ "text": format!("Late: {mark} done"), "note": "made" });
    assert!(!hear(cx, &view, ask.ticket, Ok(late.clone())), "the answer that comes after the Cancel finds nobody");
    draw(cx, handle);
    assert!(describe(cx, &view).is_empty(), "and makes no card");
    assert_eq!(held(cx), at_first, "the words, the chip, the quotes, the files and the red note are as they were");

    // The other plugin is none of that: its line is picked, its card is said yes to, and the words go to a new Thread and nowhere else.
    let ticket = pick(cx, &view, &heard, "planner");
    assert!(hear(cx, &view, ticket, Ok(json!("Task: do it"))), "the answer is this Thread's");
    assert!(yes_is_drawn(cx, handle), "the card of the plugin that stayed stands with its button");
    say_yes(cx, handle);
    assert_eq!(heard.borrow().new_threads, ["Task: do it"], "the words go where the line says, once");
    assert_eq!(held(cx), at_first, "and the draft, the quotes, the files and the red note are as they were");

    // The plugin is back and asked afresh: its card stands over the quotes and the files, and it goes again with the card out. The card is put away with one quiet line, and the red note stands as it stood.
    notes_on.set(true);
    let again = ask_for(cx, &view, &heard, OnDraft::Draft);
    assert_ne!(again.ticket, ask.ticket, "the line is asked afresh, under a ticket of its own");
    let mark = marks(&again).remove(0);
    let made = json!({ "text": format!("Report: {mark} done"), "note": "made" });
    assert!(hear(cx, &view, again.ticket, Ok(made.clone())), "the answer is this Thread's");
    assert!(yes_is_drawn(cx, handle), "the card stands with its button");
    assert_eq!(held(cx), at_first, "a card changes nothing");
    notes_on.set(false);
    assert!(withdraw(cx, &view, &["notes"]), "the card of the plugin that went was put away");
    assert!(!yes_is_drawn(cx, handle), "no button is left to say yes to");
    assert!(describe(cx, &view).is_empty(), "nothing stands");
    let said = quiet_notes(cx, &view).iter().filter(|note| note.contains("not on any more")).count();
    assert_eq!(said, 1, "one quiet line says that the plugin went");
    assert_eq!(held(cx), at_first, "the words, the chip, the quotes, the files and the red note are as they were: only the quiet line is new");
    assert!(!hear(cx, &view, again.ticket, Ok(made)), "its answer is spent");
    assert!(!hear(cx, &view, ask.ticket, Ok(late)), "so is the one that came late before it");

    // The plugin is back once more and the same line is an asking of its own: what it makes is written once with the chip where its mark stood, and one Undo takes it back with every quote, file and note still there.
    notes_on.set(true);
    let last = ask_for(cx, &view, &heard, OnDraft::Draft);
    let mark = marks(&last).remove(0);
    assert!(hear(cx, &view, last.ticket, Ok(json!({ "text": format!("Report: {mark} done"), "note": "made" }))), "the answer is this Thread's");
    draw(cx, handle);
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "Report: @README.md  done", "the rewrite took the place of the words, and the chip stands where its mark stood");
    let after = held(cx);
    assert_eq!((&after.1[0].0, &after.1[0].2), (&at_first.1[0].0, &at_first.1[0].2), "the same chip");
    assert_eq!((&after.2, &after.3, &after.4), (&at_first.2, &at_first.3, &at_first.4), "the yes touched no quote, no file and no red note");
    undo(cx, handle);
    assert_eq!(held(cx), at_first, "one Undo puts the words and the chip back, and every quote, file and note is still there");
    assert_eq!(heard.borrow().new_threads, ["Task: do it"], "nothing more was made in a new Thread");
    assert!(said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn a_plugin_that_goes_before_its_answer_is_said_and_a_selection_that_moved_is_not_and_the_other_way_round_with_the_quote_the_file_and_the_red_note_standing(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-withdrawn-moved");
    let (_guard, handle, view, heard) = draft_window(cx, "alpha beta gamma", 6..10);
    let (_planner_on, notes_on) = switches(cx, &view);
    put_on(cx, &view, "withdrawn-moved-file.txt");
    cite_by_the_bar(cx, handle, &view, "Answer 0.");
    // Cursio itself says that something went wrong: the words are the window's own.
    program_says(cx, handle, &view, vec![Event::Note { text: "Could not save the file".into(), bad: true }]);

    // All that is the person's or the window's: the words, the file and the quote that go along, and the red note.
    let held = |cx: &mut TestAppContext| (words(&view, cx), attached(cx, &view), kinds(cx, &view), warnings(cx, &view));
    let at_first = held(cx);
    assert_eq!(at_first.2, [None, Some(context::Kind::Citation)], "a file and a quote go along");
    assert_eq!(at_first.3, ["Could not save the file"], "the note is the window's");
    // How often the going of a plugin and the move of the selection were said.
    let said = |cx: &mut TestAppContext| {
        let quiet = quiet_notes(cx, &view);
        let times = |why: Stale| quiet.iter().filter(|note| note.contains(&why.words())).count();
        (times(Stale::Plugin), times(Stale::Selection))
    };
    assert_eq!(said(cx), (0, 0), "nothing was said yet");

    // The selection moves while the selected words are asked for, and then the plugin goes before it answers: the asking is put away with the line about the plugin, and what it answers late finds nobody, so
    // the move is not said.
    let ask = ask_selected(cx, &view, &heard);
    assert_eq!(ask.argument["text"], "beta", "only the selected words are given");
    cx.update(|cx| select(&view, 0..5, cx));
    notes_on.set(false);
    assert!(withdraw(cx, &view, &["notes"]), "the plugin went, so the asking was put away");
    assert!(!hear(cx, &view, ask.ticket, Ok(json!("BETA!"))), "the answer that comes after finds nobody");
    draw(cx, handle);
    assert!(describe(cx, &view).is_empty(), "and makes no card");
    assert_eq!(said(cx), (1, 0), "the going is said, and the move of the selection is not");
    assert_eq!(held(cx), at_first, "the words, the file, the quote and the red note are as they were");
    assert_eq!(field_now(cx, &view), ("alpha beta gamma".to_string(), "alpha".to_string()), "the words are selected where the person put the selection");

    // The plugin is back and the new selection is asked for. The selection moves again, and the answer comes while the plugin still stands: the move is said, and the plugin that goes after that has nothing
    // out, so it says nothing more.
    notes_on.set(true);
    let ask = ask_selected(cx, &view, &heard);
    assert_eq!(ask.argument["text"], "alpha", "the words that are selected now are given");
    cx.update(|cx| select(&view, 6..10, cx));
    assert!(hear(cx, &view, ask.ticket, Ok(json!("ALPHA"))), "the answer is this Thread's");
    draw(cx, handle);
    assert!(describe(cx, &view).is_empty(), "no card for words that are not the ones that were selected");
    notes_on.set(false);
    assert!(!withdraw(cx, &view, &["notes"]), "nothing of the plugin that went is out");
    assert_eq!(said(cx), (1, 1), "the move of the selection is said once, and the going adds nothing");
    assert_eq!(held(cx), at_first, "the words, the file, the quote and the red note are as they were");

    // The plugin is back once more, and goes first: the going is said again for this asking, and the selection that moves after it is not, for its answer finds nobody.
    notes_on.set(true);
    let ask = ask_selected(cx, &view, &heard);
    assert_eq!(ask.argument["text"], "beta");
    notes_on.set(false);
    assert!(withdraw(cx, &view, &["notes"]), "the plugin went, so the asking was put away");
    cx.update(|cx| select(&view, 0..5, cx));
    assert!(!hear(cx, &view, ask.ticket, Ok(json!("BETA!"))), "the answer that comes after finds nobody");
    draw(cx, handle);
    assert!(describe(cx, &view).is_empty(), "and makes no card");
    assert_eq!(said(cx), (2, 1), "the going is said for this asking, and the move of the selection is not");
    assert_eq!(held(cx), at_first, "the words, the file, the quote and the red note are as they were");

    // The plugin is back for good and the words that are selected now are asked for afresh: what it makes replaces those words alone, and one Undo takes it back, with the file, the quote and the note where they were.
    notes_on.set(true);
    let ask = ask_selected(cx, &view, &heard);
    assert_eq!(ask.argument["text"], "alpha");
    assert!(hear(cx, &view, ask.ticket, Ok(json!("ALPHA"))), "the answer is this Thread's");
    draw(cx, handle);
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "ALPHA beta gamma", "only the selected words were replaced");
    let after = held(cx);
    assert_eq!((&after.1, &after.2, &after.3), (&at_first.1, &at_first.2, &at_first.3), "the yes touched no file, no quote and no red note");
    undo(cx, handle);
    assert_eq!(held(cx), at_first, "one Undo puts the words back, and the file, the quote and the note are still there");
    assert_eq!(said(cx), (2, 1), "and nothing more was said");
    assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty(), "nothing was made in a new Thread and nothing was sent");
}
