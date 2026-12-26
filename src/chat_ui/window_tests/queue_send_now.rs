//! What a press on `Send now` of a line that waits tells the program: the choice `queue_send_now` of the settings. Unless the file says `steer` the press asks the
//! program to STOP the turn and say the message first, whichever agent it is (`Input::SendNowStopping`); with `steer` it is the plain `Input::SendNow`, which the agent's own way
//! answers (into the turn where it takes a message in, else a stop). A Thread that is open takes the choice up when the settings change. The keys of the field that steer
//! (`send_while_working`) are another choice and say what they always said (`send_keys.rs`). No agent runs: what the window tells it is read from `said_so`.

use super::send_flip::at_work;
use super::*;
use crate::config::QueueSendNow;

/// The press on `Send now` of the line at `place`, and what the window told the program for it.
fn pressed_now(cx: &mut TestAppContext, view: &Entity<ChatView>, place: usize, text: &str) -> Vec<chat::Input> {
    cx.update(|cx| {
        forget_told();
        view.update(cx, |view, cx| view.queue_send_now(place, text.into(), cx));
    });
    said_so()
}

/// The Thread takes the choice of the settings, as one that is open does when they change.
fn choose(cx: &mut TestAppContext, view: &Entity<ChatView>, way: QueueSendNow) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_queue_send(way, cx)));
}

#[gpui_kit::test]
fn where_the_settings_say_nothing_send_now_stops_the_turn_even_for_an_agent_that_takes_a_message_in(cx: &mut TestAppContext) {
    // Claude Code said that it takes a message into a turn: the press used to steer it, and now it stops the turn.
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &["one", "two"]));
    assert_eq!(pressed_now(cx, &view, 1, "two"), [chat::Input::SendNowStopping { at: 1, text: "two".into() }]);
}

#[gpui_kit::test]
fn where_the_settings_say_steer_it_is_the_plain_send_now_and_a_thread_that_is_open_takes_the_choice_up(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &["one", "two"]));
    choose(cx, &view, QueueSendNow::Steer);
    assert_eq!(pressed_now(cx, &view, 0, "one"), [chat::Input::SendNow { at: 0, text: "one".into() }], "the agent's own way answers it");
    choose(cx, &view, QueueSendNow::Interrupt);
    assert_eq!(pressed_now(cx, &view, 0, "one"), [chat::Input::SendNowStopping { at: 0, text: "one".into() }], "and back, with no restart");
}

#[gpui_kit::test]
fn a_delayed_press_cannot_interrupt_a_turn_for_the_replacement_row(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, at_work("Claude", true, &["first", "next"]));
    for way in [QueueSendNow::Steer, QueueSendNow::Interrupt] {
        choose(cx, &view, way);
        assert!(pressed_now(cx, &view, 0, "next").is_empty());
        assert!(pressed_now(cx, &view, usize::MAX, "first").is_empty());
        assert_eq!(pressed_now(cx, &view, 1, "next").len(), 1);
    }
}

#[test]
fn the_tip_of_the_line_says_that_the_turn_is_stopped_whichever_agent_under_interrupt_and_leaves_the_agents_own_under_steer() {
    use crate::chat_ui::send_ways::queue_send_tip;
    let new_turn = Some(crate::vendors::SEND_NOW_NEW_TURN_TIP);
    assert_eq!(queue_send_tip(QueueSendNow::Interrupt, None), new_turn, "an agent that takes the message in is stopped too, so the line says the honest thing");
    assert_eq!(queue_send_tip(QueueSendNow::Interrupt, new_turn), new_turn);
    assert_eq!(queue_send_tip(QueueSendNow::Steer, None), None, "steer: no tip where the agent takes the message into the turn");
    assert_eq!(queue_send_tip(QueueSendNow::Steer, new_turn), new_turn, "and the agent's own line where it cannot");
}

#[test]
fn what_the_press_says_is_the_one_word_of_the_choice_and_the_place_and_words_of_the_line() {
    use crate::chat_ui::send_ways::queue_send_input;
    assert_eq!(queue_send_input(QueueSendNow::Interrupt, 3, "x".into()), chat::Input::SendNowStopping { at: 3, text: "x".into() });
    assert_eq!(queue_send_input(QueueSendNow::Steer, 3, "x".into()), chat::Input::SendNow { at: 3, text: "x".into() });
}
