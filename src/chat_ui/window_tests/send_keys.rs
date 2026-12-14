//! Which key sends from the field of a Thread (`send_with`) and what the key that sends does while the agent works (`send_while_working`), read from the KEYS: Return, Shift and Return
//! and Command and Return are pressed in the field through the window (`window.press`), never the function that sends. Where Command and Return is the key that sends, Return writes a line
//! (in the field under the conversation and in the box of a message that is edited), and the empty field of a plan that waits says which key implements it. No agent runs: what the
//! window tells it is read from `said_so`, and what the field holds from the field. What the rows of the settings do is `settings_ui/window_tests/send_keys_rows.rs`; the rule as
//! plain data is the tests of `send_ways.rs`.

use super::composer_and_bar::frames_of;
use super::edit_and_revert::{click_named, the_edit_of, three_turns};
use super::message_time::size_to;
use super::plan_answer::{asked, plan_turn, settled};
use super::send_flip::{at_work, pressed, say, say_now};
use super::*;
use crate::config::{SendWhileWorking, SendWith};

/// An agent that is ready and has no turn at work.
fn idle() -> Vec<Event> {
    vec![
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "earlier".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The Thread takes the choice of the settings, as one that is open does when they change.
fn choose(cx: &mut TestAppContext, view: &Entity<ChatView>, with: SendWith, at_work: SendWhileWorking) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_send_keys(with, at_work, cx)));
}

/// `typed` in the field with the caret at `caret` and the keyboard there, then `keys` pressed in it: what the window told the agent.
fn keyed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, typed: &str, caret: Position, keys: &str) -> Vec<chat::Input> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value(typed.to_string(), window, cx);
                input.set_cursor_position(caret, window, cx);
                input.focus(window, cx);
            });
            view.empty = typed.trim().is_empty();
        });
        forget_told();
        window.press(keys, cx);
    })
    .unwrap();
    // What the field tells of a key reaches the window when the update that pressed it is over.
    cx.run_until_parked();
    said_so()
}

/// What the field holds now.
fn held(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).composer.read(cx).value().to_string())
}

#[gpui_kit::test]
fn nothing_chosen_return_sends_the_message_when_no_turn_is_at_work(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle());
    assert_eq!(pressed(cx, handle, &view, "first", &[], "enter"), vec![say("first")]);
}

#[gpui_kit::test]
fn nothing_chosen_command_return_sends_the_message_too_when_no_turn_is_at_work(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle());
    assert_eq!(pressed(cx, handle, &view, "first", &[], "secondary-enter"), vec![say("first")]);
}

#[gpui_kit::test]
fn nothing_chosen_shift_return_writes_a_line_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle());
    let told = keyed(cx, handle, &view, "first", end_of("first"), "shift-enter");
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(held(cx, &view), "first\n");
}

/// The keys are the keyboard's and not the pane's: a pane of a narrow window is no touch screen, where Return would write a line. Only what the settings say (`send_with`) decides it.
#[gpui_kit::test]
fn return_sends_in_a_narrow_pane_as_it_does_in_a_wide_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle());
    size_to(cx, handle, 560.0, 700.0);
    assert_eq!(pressed(cx, handle, &view, "first", &[], "enter"), vec![say("first")]);
}

#[gpui_kit::test]
fn shift_return_writes_a_line_in_a_narrow_pane_as_it_does_in_a_wide_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle());
    size_to(cx, handle, 560.0, 700.0);
    let told = keyed(cx, handle, &view, "first", end_of("first"), "shift-enter");
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(held(cx, &view), "first\n");
}

#[gpui_kit::test]
fn where_command_return_sends_return_writes_a_line_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle());
    choose(cx, &view, SendWith::CommandReturn, SendWhileWorking::Queue);
    let told = keyed(cx, handle, &view, "first", end_of("first"), "enter");
    assert!(told.is_empty(), "Return sent nothing: {told:?}");
    assert_eq!(held(cx, &view), "first\n", "and wrote a line");
}

#[gpui_kit::test]
fn where_command_return_sends_the_line_is_written_where_the_caret_stands(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle());
    choose(cx, &view, SendWith::CommandReturn, SendWhileWorking::Queue);
    let told = keyed(cx, handle, &view, "abcd", Position::new(0, 2), "enter");
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(held(cx, &view), "ab\ncd", "a letter would have gone there too");
}

#[gpui_kit::test]
fn where_command_return_sends_shift_return_still_writes_a_line(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle());
    choose(cx, &view, SendWith::CommandReturn, SendWhileWorking::Queue);
    let told = keyed(cx, handle, &view, "first", end_of("first"), "shift-enter");
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(held(cx, &view), "first\n");
}

#[gpui_kit::test]
fn where_command_return_sends_command_return_sends_the_message(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle());
    choose(cx, &view, SendWith::CommandReturn, SendWhileWorking::Queue);
    assert_eq!(pressed(cx, handle, &view, "first", &[], "secondary-enter"), vec![say("first")]);
}

#[gpui_kit::test]
fn the_choice_is_given_back_when_the_settings_say_return_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle());
    choose(cx, &view, SendWith::CommandReturn, SendWhileWorking::Steer);
    choose(cx, &view, SendWith::Return, SendWhileWorking::Queue);
    assert_eq!(pressed(cx, handle, &view, "first", &[], "enter"), vec![say("first")], "Return sends again, with no restart");
}

#[gpui_kit::test]
fn where_steer_is_chosen_return_takes_the_message_into_the_turn_where_the_agent_takes_one_in(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &[]));
    choose(cx, &view, SendWith::Return, SendWhileWorking::Steer);
    let told = pressed(cx, handle, &view, "and also this", &[], "enter");
    assert_eq!(told, vec![say("and also this"), say_now(0, "and also this")], "told as a message that waits, then sent now");
}

#[gpui_kit::test]
fn where_steer_is_chosen_command_return_is_the_one_that_queues(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &[]));
    choose(cx, &view, SendWith::Return, SendWhileWorking::Steer);
    let told = pressed(cx, handle, &view, "and also this", &[], "secondary-enter");
    assert_eq!(told, vec![say("and also this")], "no Send now follows: it waits for the turn to end");
}

#[gpui_kit::test]
fn where_steer_is_chosen_an_agent_that_cannot_take_a_message_in_still_has_it_queued(cx: &mut TestAppContext) {
    // Claude Code's adapter has not said that it takes a message into a turn: a Send now would stop the turn, and no key does that.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", false, &[]));
    choose(cx, &view, SendWith::Return, SendWhileWorking::Steer);
    let told = pressed(cx, handle, &view, "and also this", &[], "enter");
    assert_eq!(told, vec![say("and also this")], "it queues, and the turn is not stopped");
}

#[gpui_kit::test]
fn where_steer_is_chosen_files_are_queued_where_the_agent_takes_words_into_a_turn_and_no_more(cx: &mut TestAppContext) {
    // Codex's `turn/steer` carries words and nothing else: the engine would stop the turn for these files, so Return queues the message with them.
    let shot = a_file("send-keys-shot.png");
    let paths = vec![shot.to_str().unwrap().to_string()];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Codex", false, &[]));
    choose(cx, &view, SendWith::Return, SendWhileWorking::Steer);
    let told = pressed(cx, handle, &view, "look at this", std::slice::from_ref(&shot), "enter");
    assert_eq!(told, vec![chat::Input::Say { text: "look at this".into(), files: paths }], "queued with its files");
}

#[gpui_kit::test]
fn where_command_return_sends_and_queues_command_return_queues_the_message_at_work(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &[]));
    choose(cx, &view, SendWith::CommandReturn, SendWhileWorking::Queue);
    let told = pressed(cx, handle, &view, "and also this", &[], "secondary-enter");
    assert_eq!(told, vec![say("and also this")], "the key that sends queues, as it was asked to");
}

#[gpui_kit::test]
fn where_command_return_sends_and_steers_command_return_takes_the_message_into_the_turn_behind_the_ones_that_wait(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &["first waiting"]));
    choose(cx, &view, SendWith::CommandReturn, SendWhileWorking::Steer);
    let told = pressed(cx, handle, &view, "this one now", &[], "secondary-enter");
    assert_eq!(told, vec![say("this one now"), say_now(1, "this one now")], "one waits before it: it is the second, at place 1");
}

#[gpui_kit::test]
fn where_command_return_sends_return_at_work_writes_a_line_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &[]));
    choose(cx, &view, SendWith::CommandReturn, SendWhileWorking::Steer);
    let told = keyed(cx, handle, &view, "and also this", end_of("and also this"), "enter");
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(held(cx, &view), "and also this\n");
}

#[gpui_kit::test]
fn the_line_of_the_chat_step_says_the_keys_that_are_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &[]));
    for (with, working, line) in [
        (SendWith::Return, SendWhileWorking::Queue, "Return Queue, Command-Return Steer"),
        (SendWith::Return, SendWhileWorking::Steer, "Return Steer, Command-Return Queue"),
        (SendWith::CommandReturn, SendWhileWorking::Queue, "Return New line, Command-Return Queue"),
        (SendWith::CommandReturn, SendWhileWorking::Steer, "Return New line, Command-Return Steer"),
    ] {
        choose(cx, &view, with, working);
        cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).send_describe(cx).as_deref(), Some(line))).unwrap();
    }
}

#[gpui_kit::test]
fn with_no_turn_at_work_the_line_of_the_chat_step_says_something_only_where_return_is_a_line(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle());
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).send_describe(cx), None, "both keys send and there is nothing to say")).unwrap();
    choose(cx, &view, SendWith::CommandReturn, SendWhileWorking::Queue);
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).send_describe(cx).as_deref(), Some("Return New line, Command-Return Send"))).unwrap();
}

#[gpui_kit::test]
fn where_command_return_sends_the_box_of_a_message_takes_return_as_a_line_and_command_return_sends_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    choose(cx, &view, SendWith::CommandReturn, SendWhileWorking::Queue);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        window.press("enter", cx);
    })
    .unwrap();
    // What the field tells of a key reaches the window when the update that pressed it is over.
    cx.update_window(handle, |_, window, cx| {
        assert!(the_edit_of(&view, cx).is_some_and(|(_, words, _)| words == "second\n"), "Return adds a line: {:?}", the_edit_of(&view, cx));
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 9, "and nothing was sent");
        window.input("again", cx);
        window.press("secondary-enter", cx);
    })
    .unwrap();
    // What the field tells of a key reaches the window when the update that pressed it is over.
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(the_edit_of(&view, cx), None, "Command and Return sent it");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 3);
        assert_eq!(view.read(cx).recall.said.last().map(|said| said.text.as_str()), Some("second\nagain"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn where_command_return_sends_the_empty_field_of_a_plan_says_which_key_implements_it_and_return_implements_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, plan_turn(true));
    choose(cx, &view, SendWith::CommandReturn, SendWhileWorking::Queue);
    cx.update_window(handle, |_, window, cx| {
        settled(window, cx, 900.0);
        assert_eq!(view.read(cx).says, "Tell it what to change, or press Command-Enter to implement", "the empty field says the key that does it");
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.focus(window, cx)));
        forget_told();
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(said_so().is_empty(), "Return is a line here and implements nothing: {:?}", said_so());
}

#[gpui_kit::test]
fn where_command_return_sends_command_return_on_the_empty_field_of_a_plan_implements_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, plan_turn(true));
    choose(cx, &view, SendWith::CommandReturn, SendWhileWorking::Queue);
    cx.update_window(handle, |_, window, cx| {
        settled(window, cx, 900.0);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.focus(window, cx)));
        forget_told();
        window.press("secondary-enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), [chat::Input::Answer { ask: 1, choice: Some(0) }], "the key that sends is Implement on the empty field");
}

#[gpui_kit::test]
fn nothing_chosen_the_empty_field_of_a_plan_still_says_enter_and_return_implements_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, plan_turn(true));
    cx.update_window(handle, |_, window, cx| {
        settled(window, cx, 900.0);
        assert_eq!(view.read(cx).says, "Tell it what to change, or press Enter to implement");
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.focus(window, cx)));
        forget_told();
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), [chat::Input::Answer { ask: 1, choice: Some(0) }], "as it always was");
}
