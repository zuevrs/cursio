//! The field that changes what was said already (b3285, `edit_session.rs`) in a window of GPUI's test context: a queued message taken back to be changed has a banner with a Cancel over
//! the card, the empty field says what it is changing, Cancel and Escape put the message back where it stood and the field as it was, Send puts the changed message in the same place,
//! and the goal can be written again from its line. No agent runs: the program of the pane is told by hand, and what the window told the agent is read from `told`.

use super::edit_and_revert::{click_named, drawn_at};
use super::foot_height::drawn_with_card;
use super::held_messages::{hear, on_its_way, say, up};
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
