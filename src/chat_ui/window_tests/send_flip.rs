//! Command and Return while the agent works (`t1`, `build138_thread_send_models`): where the agent takes a message into the turn that is at work, the
//! message is sent in at once (told as a message that waits and then pressed `Send now`); where it cannot, the key does what Return does; with no turn
//! at work it does what Return does too. No agent runs: what the window tells it is read from `said_so`.

use super::*;

/// What an agent that is ready has said: its name, whether it said that it takes a message into a turn, a turn at work and `waiting` messages behind it.
pub(super) fn at_work(who: &str, takes_in_turn: bool, waiting: &[&str]) -> Vec<Event> {
    let mut said = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    if takes_in_turn {
        said.push(Event::TakesInTurn { can: true });
    }
    said.push(Event::User { text: "running turn".into(), queued: false, files: Vec::new() });
    said.push(Event::Working { doing: Some("thinking".into()), secs: 0 });
    said.extend(waiting.iter().map(|text| Event::User { text: (*text).into(), queued: true, files: Vec::new() }));
    said
}

/// `typed` written in the field with `files` attached, the keyboard in the field and `keys` pressed there: what the window told the agent.
pub(super) fn pressed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, typed: &str, files: &[PathBuf], keys: &str) -> Vec<chat::Input> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            if !files.is_empty() {
                view.attach(files, cx);
            }
            view.composer.update(cx, |input, cx| {
                input.set_value(typed.to_string(), window, cx);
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

pub(super) fn say(text: &str) -> chat::Input {
    chat::Input::Say { text: text.into(), files: Vec::new() }
}

pub(super) fn say_now(at: usize, text: &str) -> chat::Input {
    chat::Input::SendNow { at, text: text.into() }
}

#[gpui_kit::test]
fn command_return_at_work_sends_the_message_in_at_once_where_the_agent_says_it_takes_one_in(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &[]));
    let told = pressed(cx, handle, &view, "and also this", &[], "secondary-enter");
    assert_eq!(told, vec![say("and also this"), say_now(0, "and also this")], "told as a message that waits, then sent now, in the place it has in the strip");
}

#[gpui_kit::test]
fn command_return_steers_codex_by_what_its_card_says_with_no_word_from_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Codex", false, &[]));
    let told = pressed(cx, handle, &view, "use the other table", &[], "secondary-enter");
    assert_eq!(told, vec![say("use the other table"), say_now(0, "use the other table")]);
}

#[gpui_kit::test]
fn the_steer_stands_behind_the_messages_that_already_wait_and_is_pressed_at_its_own_place(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &["first waiting", "second waiting"]));
    let told = pressed(cx, handle, &view, "this one now", &[], "secondary-enter");
    assert_eq!(told, vec![say("this one now"), say_now(2, "this one now")], "two wait before it: it is the third, at place 2, and the engine moves it to the front");
}

#[gpui_kit::test]
fn return_alone_at_work_only_queues_the_message_as_it_always_did(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &[]));
    let told = pressed(cx, handle, &view, "and also this", &[], "enter");
    assert_eq!(told, vec![say("and also this")], "no Send now follows: the message waits for the turn to end");
}

#[gpui_kit::test]
fn command_return_with_an_agent_that_cannot_take_a_message_in_does_what_return_does(cx: &mut TestAppContext) {
    // Claude Code's adapter has not said `_meta.steering.supported`: a Send now would stop the turn, and this key never does that.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", false, &[]));
    let told = pressed(cx, handle, &view, "and also this", &[], "secondary-enter");
    assert_eq!(told, vec![say("and also this")], "it queues, as Return does: no key of the field does nothing and none stops the turn");
}

/// A file for a message to carry, as the paths of the wire have it.
fn shot() -> (PathBuf, Vec<String>) {
    let shot = a_file("steer-shot.png");
    let paths = vec![shot.to_str().unwrap().to_string()];
    (shot, paths)
}

#[gpui_kit::test]
fn command_return_with_files_steers_where_the_agent_takes_files_into_a_turn(cx: &mut TestAppContext) {
    // Claude Code's steering request carries the whole message, its files too.
    let (shot, paths) = shot();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &[]));
    let told = pressed(cx, handle, &view, "look at this", std::slice::from_ref(&shot), "secondary-enter");
    assert_eq!(told, vec![chat::Input::Say { text: "look at this".into(), files: paths }, say_now(0, "look at this")]);
}

#[gpui_kit::test]
fn command_return_with_files_queues_where_the_agent_takes_words_into_a_turn_and_no_more(cx: &mut TestAppContext) {
    // Codex's `turn/steer` carries words and nothing else: the engine would stop the turn for these files, so the key queues the message.
    let (shot, paths) = shot();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Codex", false, &[]));
    let told = pressed(cx, handle, &view, "look at this", std::slice::from_ref(&shot), "secondary-enter");
    assert_eq!(told, vec![chat::Input::Say { text: "look at this".into(), files: paths }], "queued with its files, and the turn is not stopped");
}

#[gpui_kit::test]
fn command_return_with_no_turn_at_work_sends_as_return_does(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "earlier".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let told = pressed(cx, handle, &view, "next question", &[], "secondary-enter");
    assert_eq!(told, vec![say("next question")], "idle: the message goes at once, and nothing is pressed Send now");
}

#[gpui_kit::test]
fn command_return_with_nothing_written_does_nothing_that_return_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &[]));
    let told = pressed(cx, handle, &view, "", &[], "secondary-enter");
    assert!(told.is_empty(), "an empty field sends nothing, whichever key: {told:?}");
}

#[gpui_kit::test]
fn the_line_of_the_chat_step_says_that_command_return_steers_where_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Codex", false, &[]));
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).send_describe(cx).as_deref(), Some("Return Queue, Command-Return Steer"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_of_the_chat_step_says_that_an_agent_that_cannot_steer_queues_for_both_keys_and_why(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Claude", false, &[]));
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).send_describe(cx).as_deref(), Some("Return Queue, Command-Return Queue (This agent takes it only when its turn ends)"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_of_the_chat_step_is_not_there_with_no_turn_at_work(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).send_describe(cx), None, "both keys send and there is nothing to say");
    })
    .unwrap();
}
