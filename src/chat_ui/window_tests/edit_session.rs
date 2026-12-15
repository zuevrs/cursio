//! The field that changes what was said already (b3285, `edit_session.rs`) in a window of GPUI's test context: a queued message taken back to be changed has a banner with a Cancel over
//! the card, the empty field says what it is changing, Cancel and Escape put the message back where it stood and the field as it was, Send puts the changed message in the same place,
//! and the goal can be written again from its line. No agent runs: the program of the pane is told by hand, and what the window told the agent is read from `told`.
//! The failures of the link are made on purpose and the same way each time (`link_rule`): a window whose session is let go of, and a rule that says which command the link takes.

use std::cell::Cell;
use std::rc::Rc;

use super::edit_and_revert::{click_named, drawn_at};
use super::foot_height::drawn_with_card;
use super::held_messages::{hear, on_its_way, say, up};
use super::link_rule;
use super::*;
use crate::chat::{Event, Goal, Input};

/// The field has these words in it, and its flag of being empty is set as its change would set it (`set_value` makes no change that the view hears).
fn write(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, words: &str) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
        view.empty = words.trim().is_empty();
    });
}

/// A turn at work, and three follow-ups that wait behind it.
fn three_wait() -> Vec<Event> {
    let user = |text: &str, queued: bool| Event::User { text: text.into(), queued, files: Vec::new() };
    vec![user("Running turn", false), Event::Working { doing: Some("Inspecting".into()), secs: 3 }, user("one", true), user("two", true), user("three", true)]
}

fn say_again(text: &str) -> Input {
    Input::Say { text: text.into(), files: Vec::new() }
}

#[gpui_kit::test]
fn a_queued_message_taken_back_to_be_changed_has_a_banner_and_cancel_puts_it_back_where_it_stood_with_the_field_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_wait());
    cx.update_window(handle, |_, window, cx| {
        let rest = drawn_at(window, cx, 900.0);
        assert!(!rest.contains_key("chat-edit-banner"), "no banner while nothing is changed: {:?}", names_with(&rest, "chat-edit"));
        write(window, cx, &view, "half a thought");
        forget_told();
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), Vec::new(), window, cx));
        assert!(view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "two");
        assert_eq!(said_so(), vec![Input::Unqueue { at: 1, text: "two".into() }], "the message is taken out of the queue");
        let open = drawn_at(window, cx, 900.0);
        assert!(open.contains_key("chat-edit-banner") && open.contains_key("chat-edit-cancel"), "the banner and its Cancel are drawn: {:?}", names_with(&open, "chat-edit"));
        let (banner, field) = (open["chat-edit-banner"], open["chat-field"]);
        assert!(banner.1 + banner.3 <= field.1 + 0.5, "the banner stands over the card: {banner:?} {field:?}");
        // The words are taken out of the field: it says what it is changing.
        write(window, cx, &view, "");
        let _ = drawn_at(window, cx, 900.0);
        let said = view.read(cx).edit_session.as_ref().expect("a session").placeholder();
        assert_eq!(view.read(cx).says, said, "the empty field says what is being changed");
        write(window, cx, &view, "two");
        forget_told();
        click_named(window, cx, "chat-edit-cancel");
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "half a thought", "the field has the words it had");
        // Said as a follow-up that waits, which puts it last of the three that waited (the window holds `one` and `three`: two places), and moved to the place that it had.
        assert_eq!(said_so(), vec![say_again("two"), Input::QueueMove { from: 2, to: 1, text: None }]);
        let after = drawn_at(window, cx, 900.0);
        assert!(!after.contains_key("chat-edit-banner"), "the banner is gone with the session: {:?}", names_with(&after, "chat-edit"));
        assert_ne!(view.read(cx).says, said, "and the field says its ordinary words again");
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_in_the_field_cancels_the_session_and_does_not_stop_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_wait());
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.queue_edit(0, "one".into(), Vec::new(), window, cx));
        write(window, cx, &view, "");
        let _ = drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        forget_told();
        window.press("escape", cx);
        assert!(!view.read(cx).editing_what_was_said(), "Escape is the Cancel of the banner");
        assert_eq!(said_so(), vec![say_again("one"), Input::QueueMove { from: 2, to: 1, text: None }, Input::QueueMove { from: 1, to: 0, text: None }], "the message is back first of the three, and the agent was not stopped");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_was_changed_and_sent_stands_in_the_queue_where_it_stood(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_wait());
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.queue_edit(0, "one".into(), Vec::new(), window, cx));
        write(window, cx, &view, "one, with more");
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_so(), vec![say_again("one, with more"), Input::QueueMove { from: 2, to: 1, text: None }, Input::QueueMove { from: 1, to: 0, text: None }], "told last of those that wait, then moved to the front where it stood");
        assert!(!view.read(cx).editing_what_was_said(), "the session ends with the send");
        assert_eq!(view.read(cx).draft(cx), "", "and the field is empty, as after any send");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_waited_for_the_agent_to_come_up_goes_back_among_those_that_wait_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // The first message of a Thread that begins is a row of the conversation; the places below are those of the lines of the strip.
        for words in ["row", "one", "two", "three"] {
            say(&view, words, window, cx);
        }
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), Vec::new(), window, cx));
        assert_eq!(view.read(cx).held_words(), ["row", "one", "three"]);
        assert!(view.read(cx).editing_what_was_said());
        view.update(cx, |view, cx| view.cancel_edit(window, cx));
        assert_eq!(view.read(cx).held_words(), ["row", "one", "two", "three"], "back where it stood, among those that wait for the agent");
        assert!(super::held_messages::told_words().is_empty(), "and nothing was told to an agent that is not up");
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![up()]);
    assert_eq!(super::held_messages::told_words(), ["row", "one", "two", "three"], "told in the order they were said, each once");
}

#[gpui_kit::test]
fn a_second_edit_while_one_lasts_changes_nothing_and_only_gives_the_field_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_wait());
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.queue_edit(0, "one".into(), Vec::new(), window, cx));
        forget_told();
        view.update(cx, |view, cx| view.queue_edit(0, "two".into(), Vec::new(), window, cx));
        assert!(said_so().is_empty(), "the second message stays in the queue: {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "one", "the field holds the first, whose session it is");
    })
    .unwrap();
}

fn the_goal(actions: Option<Vec<String>>) -> Vec<Event> {
    vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Goal { goal: Some(Goal { id: "g-1".into(), objective: "Make the build green".into(), status: "active".into(), actions, ..Goal::default() }) },
    ]
}

#[gpui_kit::test]
fn the_goal_is_written_again_from_its_line_and_cancel_leaves_it_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, the_goal(None));
    cx.update_window(handle, |_, window, cx| {
        write(window, cx, &view, "half a thought");
        let boxes = drawn_with_card(window, cx, &view, "chat-foot-chip-plan", 760.0);
        assert!(boxes.contains_key("chat-goal-edit"), "an Edit stands on the goal's line: {:?}", names_with(&boxes, "chat-goal"));
        assert!(boxes["chat-goal-edit"].0 < boxes["chat-goal-pause"].0, "before the buttons that were there");
        forget_told();
        click_named(window, cx, "chat-goal-edit");
        assert!(view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "Make the build green", "the objective is in the field");
        assert!(said_so().is_empty(), "nothing is said to the agent by the press");
        // The card of the plan floats over the banner, so it gives way: the Cancel is the only thing under the pointer where it stands.
        assert_eq!(view.read(cx).foot_open(), None, "the card that held the Edit is shut");
        let open = drawn_at(window, cx, 760.0);
        assert!(open.contains_key("chat-edit-banner") && open.contains_key("chat-edit-cancel"), "{:?}", names_with(&open, "chat-edit"));
        click_named(window, cx, "chat-edit-cancel");
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "half a thought", "the field has its words again");
        assert!(said_so().is_empty(), "and the goal was never touched: {:?}", said_so());
    })
    .unwrap();
}

#[gpui_kit::test]
fn send_in_a_session_about_the_goal_makes_the_goal_again_with_the_new_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, the_goal(None));
    cx.update_window(handle, |_, window, cx| {
        write(window, cx, &view, "half a thought");
        view.update(cx, |view, cx| view.begin_goal_edit(window, cx));
        assert!(view.read(cx).editing_what_was_said());
        // An empty field says nothing: Cancel is the way out.
        write(window, cx, &view, "  ");
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        assert!(said_so().is_empty() && view.read(cx).editing_what_was_said(), "nothing to make the goal of: {:?}", said_so());
        write(window, cx, &view, "Make the build green and the tests too");
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(
            said_so(),
            vec![Input::Goal { op: "drop".into(), objective: None }, Input::Goal { op: "create".into(), objective: Some("Make the build green and the tests too".into()) }],
            "the goal that was is dropped and the new one is made"
        );
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "half a thought", "the field has the words it had before");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_goal_that_the_agent_keeps_as_state_of_its_session_begins_no_session(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, the_goal(Some(vec!["set".into(), "clear".into()])));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 760.0);
        assert!(!boxes.contains_key("chat-goal-edit"), "{:?}", names_with(&boxes, "chat-goal"));
        view.update(cx, |view, cx| view.begin_goal_edit(window, cx));
        assert!(!view.read(cx).editing_what_was_said(), "nothing is begun for a goal that this window cannot make again");
    })
    .unwrap();
}

// ---- the commands that the link did not take (`link_rule`: the failure is made between two commands of one press, the same way each time)

/// A link that takes every command while its switch is set and none while it is not. The pane is a session that is let go of, so the switch is all there is to the link. The guard that
/// comes with it ends the rule when it is dropped: it is kept for the whole test.
fn link_you_can_break() -> (Rc<Cell<bool>>, impl Drop) {
    let (switch, guard) = link_that_refuses(|_| true);
    switch.set(true);
    (switch, guard)
}

/// A link that takes every command but the ones that `refused` names, and those too once the switch that comes with it is set (it is not, to begin with).
fn link_that_refuses(refused: fn(&Input) -> bool) -> (Rc<Cell<bool>>, impl Drop) {
    let mended = Rc::new(Cell::new(false));
    let rule = Rc::clone(&mended);
    (mended, link_rule::follow(move |input| rule.get() || !refused(input)))
}

fn is_a_move(input: &Input) -> bool {
    matches!(input, Input::QueueMove { .. })
}

/// Escape, pressed with the keyboard in the field (the key is the Cancel of the banner while a session lasts).
fn press_escape_in_the_field(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) {
    view.update(cx, |view, cx| window.focus(&view.focus, cx));
    window.press("escape", cx);
}

#[gpui_kit::test]
fn a_cancel_that_the_link_did_not_take_keeps_the_message_with_its_file_and_the_draft_and_the_press_after_it_puts_it_back_once(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, three_wait());
    let (link, _link) = link_you_can_break();
    let (draft, two) = (a_file("link-draft.txt"), a_file("link-two.txt"));
    let (draft_path, two_path) = (draft.to_str().unwrap().to_string(), two.to_str().unwrap().to_string());
    let say_two = Input::Say { text: "two".into(), files: vec![two_path.clone()] };
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&draft), cx));
        write(window, cx, &view, "half a thought");
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), vec![two_path.clone()], window, cx));
        assert!(view.read(cx).editing_what_was_said(), "the link took the message out of the queue");
        assert_eq!(view.read(cx).attached(), [draft_path.clone(), two_path.clone()]);
        // The link breaks while the Thread is still ready, and Escape is pressed: the message cannot be told.
        link.set(false);
        let _ = drawn_at(window, cx, 900.0);
        forget_told();
        press_escape_in_the_field(window, cx, &view);
        assert_eq!(said_so(), vec![say_two.clone()], "the message was told, and nothing was moved after it: it did not go");
        assert!(view.read(cx).editing_what_was_said(), "so the session stands, and nothing was put back");
        assert_eq!(view.read(cx).draft(cx), "two", "the words are in the field");
        assert_eq!(view.read(cx).attached(), [draft_path.clone(), two_path.clone()], "and the file of the message with them, beside the file of the draft");
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "and the Thread says that it did not go");
        let open = drawn_at(window, cx, 900.0);
        assert!(open.contains_key("chat-edit-banner") && open.contains_key("chat-edit-cancel"), "the banner stands: {:?}", names_with(&open, "chat-edit"));
        // The words are taken out of the field and the key is pressed again with the link still down: it asks the link again, it is still the key of the session, and the agent that works
        // is not stopped by it.
        write(window, cx, &view, "");
        forget_told();
        press_escape_in_the_field(window, cx, &view);
        assert_eq!(said_so(), vec![say_two.clone()], "told again, and nothing else: no stop");
        assert!(view.read(cx).editing_what_was_said());
        // The link is back: Cancel tells the message once, with its file, moves it to the place that it had, and gives the field the draft.
        link.set(true);
        forget_told();
        click_named(window, cx, "chat-edit-cancel");
        assert_eq!(said_so(), vec![say_two.clone(), Input::QueueMove { from: 2, to: 1, text: None }], "told once, and moved to where it stood");
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "half a thought", "the field has the words it had");
        assert_eq!(view.read(cx).attached(), [draft_path.clone()], "and its own file only: the file of the message went with the message");
        // Nothing is told a second time by what follows, and the next change of a message is an ordinary one.
        forget_told();
        assert!(!view.update(cx, |view, cx| view.cancel_edit(window, cx)), "there is no session left to cancel");
        let _ = drawn_at(window, cx, 900.0);
        assert!(said_so().is_empty(), "nothing is told again: {:?}", said_so());
        view.update(cx, |view, cx| view.queue_edit(0, "one".into(), Vec::new(), window, cx));
        assert!(view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "one");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_move_that_the_link_did_not_take_after_the_message_was_told_leaves_it_in_the_queue_and_it_is_never_told_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, three_wait());
    let (_mended, _link) = link_that_refuses(is_a_move);
    let draft = a_file("link-moves.txt");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&draft), cx));
        write(window, cx, &view, "half a thought");
        view.update(cx, |view, cx| view.queue_edit(0, "one".into(), Vec::new(), window, cx));
        forget_told();
        view.update(cx, |view, cx| view.cancel_edit(window, cx));
        assert_eq!(said_so(), vec![say_again("one"), Input::QueueMove { from: 2, to: 1, text: None }], "the message was told, the first move did not go, and none was tried after it");
        assert!(!view.read(cx).editing_what_was_said(), "the message is in the queue: the session is over");
        assert_eq!(view.read(cx).draft(cx), "half a thought", "and the field has its words again");
        assert_eq!(view.read(cx).attached(), [draft.to_str().unwrap()], "and its file");
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "the Thread says that the move did not go");
        // Another Escape or Cancel has no session to put back: the message is not told a second time.
        forget_told();
        assert!(!view.update(cx, |view, cx| view.cancel_edit(window, cx)));
        let _ = drawn_at(window, cx, 900.0);
        assert!(said_so().is_empty(), "nothing is told again: {:?}", said_so());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_changed_message_that_the_link_did_not_take_stays_in_the_field_and_the_press_after_it_tells_it_once_and_puts_it_where_it_stood(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, three_wait());
    let (link, _link) = link_you_can_break();
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.queue_edit(0, "one".into(), Vec::new(), window, cx));
        write(window, cx, &view, "one, with more");
        link.set(false);
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_so(), vec![say_again("one, with more")], "told, and it did not go: no move after it");
        assert!(view.read(cx).editing_what_was_said(), "the session stands");
        assert_eq!(view.read(cx).draft(cx), "one, with more", "with the changed words in the field");
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING]);
        link.set(true);
        forget_told();
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(said_so(), vec![say_again("one, with more"), Input::QueueMove { from: 2, to: 1, text: None }, Input::QueueMove { from: 1, to: 0, text: None }], "told once, to the front where it stood");
        assert!(!view.read(cx).editing_what_was_said());
        assert_eq!(view.read(cx).draft(cx), "", "and the field is empty, as after any send");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_taken_back_after_the_program_ended_waits_for_the_thread_to_come_back_with_the_link_down_too(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, three_wait());
    let (link, _link) = link_you_can_break();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), Vec::new(), window, cx));
        assert!(view.read(cx).editing_what_was_said());
    })
    .unwrap();
    link.set(false);
    hear(cx, handle, &terminal, vec![Event::Over]);
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        view.update(cx, |view, cx| view.cancel_edit(window, cx));
        assert!(!view.read(cx).editing_what_was_said(), "Cancel ends the session: it has nothing to tell");
        assert!(said_so().is_empty(), "the program is gone, and nobody is told: {:?}", said_so());
        assert_eq!(view.read(cx).held_words(), ["two"], "the message is not lost: it waits for the Thread to come back");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_waited_for_the_agent_goes_back_among_those_that_wait_with_the_link_down_and_is_told_once_when_both_are_there(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, on_its_way());
    let (link, _link) = link_you_can_break();
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // The first message of a Thread that begins is a row of the conversation; the places below are those of the lines of the strip.
        for words in ["row", "one", "two", "three"] {
            say(&view, words, window, cx);
        }
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), Vec::new(), window, cx));
        assert_eq!(view.read(cx).held_words(), ["row", "one", "three"]);
        link.set(false);
        view.update(cx, |view, cx| view.cancel_edit(window, cx));
        assert!(!view.read(cx).editing_what_was_said(), "it waits for the agent, and tells nobody, so the link is not asked");
        assert_eq!(view.read(cx).held_words(), ["row", "one", "two", "three"], "back where it stood, among those that wait for the agent");
        assert!(super::held_messages::told_words().is_empty());
    })
    .unwrap();
    link.set(true);
    hear(cx, handle, &terminal, vec![up()]);
    assert_eq!(super::held_messages::told_words(), ["row", "one", "two", "three"], "told in the order they were said, each once");
}
