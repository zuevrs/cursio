//! A press on an offer of a card of the Board when the question is not the one that was drawn, or is answered while the person is in the Board (`Workspace::board_choose`,
//! `ChatView::answer_from_board`): the agent is told nothing for a card that is out of date, the card says why, and the Board stays where it was with the keyboard in it. The
//! windows are of GPUI's test platform; the agent is a stand-in that tells what a Thread's program tells.

use super::height_tests::window_with_threads;
use super::lanes_tests::boxes;
use super::names_tests::{Opened, open};
use super::*;
use crate::chat::{AskKind, Detail, Event, Input};
use crate::chat_ui::ChatView;
use crate::workspace::notify_actions::Declined;
use crate::workspace::popover_kit;
use gpui_kit::{Entity, TestAppContext};

/// A window of the Board, open over the second of two tabs (the Thread of `pane` that asks leave to run a command is in the first), so that a press that took the person to the
/// tab of the card would be seen to.
fn board_with_an_ask(cx: &mut TestAppContext, pane: PaneId) -> Opened {
    let opened = window_with_threads(cx, (1440.0, 900.0), pane, 1, 1);
    opened.2.update(cx, |ws, _| ws.active = 1);
    open(cx, &opened);
    boxes(cx, &opened);
    opened
}

/// What the card of the first tab says under its facts: a note of a button takes the place of the question.
fn said_by_the_card(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        ws.inbox_face(0, &laid, &agents, &titles, overview, false, cx).glance.said
    })
}

/// What the agent of `pane` tells: it took an answer that was given somewhere else, and asks `next` after it (nothing, when it asks no more).
fn moves_on(cx: &mut TestAppContext, (_, _, workspace): &Opened, pane: PaneId, next: Vec<Event>) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Answered { id: 1, label: Some("Allow once".to_string()), ok: true }], cx);
            terminal.hears(&next, cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// The agent asks leave to run another command, as ask `number`, with the same three buttons.
fn asks_again(number: u64, command: &str) -> Vec<Event> {
    vec![
        Event::ToolBegan { id: format!("call-{number}"), title: command.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: number,
            what: AskKind::Permission,
            title: command.into(),
            details: vec![Detail::Output(format!("$ {command}"))],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: crate::chat::Shape::default(),
        },
    ]
}

/// The first button of the card as it is drawn for ask `number`: `Allow once`.
fn allow_once(number: u64) -> Pressed {
    Pressed { option: 0, risk: crate::waiting::Risk::Allow, label: "Allow once".to_string(), thread: true, ask: Some(number) }
}

/// The press of `pressed` on the card of tab 0, as the card's button makes it.
fn choose(cx: &mut TestAppContext, (_, handle, workspace): &Opened, pane: PaneId, pressed: &Pressed) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.board_choose(0, Some(pane), pressed, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn board_is_open_over_the_front_tab(cx: &mut TestAppContext, opened: &Opened) -> bool {
    opened.2.read_with(cx, |ws, _| ws.overview.is_some() && ws.active == 1)
}

#[gpui_kit::test]
fn a_card_whose_question_was_answered_elsewhere_says_so_and_the_board_stays_where_it_was(cx: &mut TestAppContext) {
    let opened = board_with_an_ask(cx, 360);
    moves_on(cx, &opened, 360, Vec::new());
    ChatView::forget_told();
    choose(cx, &opened, 360, &allow_once(1));
    assert!(ChatView::said_so().is_empty(), "nothing was told to the agent");
    assert!(board_is_open_over_the_front_tab(cx, &opened), "the Board is still open and the person was not taken to the tab of the card");
    assert_eq!(said_by_the_card(cx, &opened.2), Declined::Gone.words(), "the card says that it is not asked any more");
}

#[gpui_kit::test]
fn a_card_that_is_a_frame_old_does_not_let_the_next_call_and_a_card_drawn_for_it_does(cx: &mut TestAppContext) {
    let opened = board_with_an_ask(cx, 365);
    moves_on(cx, &opened, 365, asks_again(2, "rm -rf target"));
    ChatView::forget_told();
    choose(cx, &opened, 365, &allow_once(1));
    assert!(ChatView::said_so().is_empty(), "the call that the agent asks now was not let by the card of the one before it");
    assert!(board_is_open_over_the_front_tab(cx, &opened));
    assert_eq!(said_by_the_card(cx, &opened.2), Declined::Gone.words());
    choose(cx, &opened, 365, &allow_once(2));
    assert_eq!(ChatView::said_so(), [Input::Answer { ask: 2, choice: Some(0) }], "a card that is drawn for the new ask is given, as the Thread's own button gives it");
    assert!(board_is_open_over_the_front_tab(cx, &opened), "and the Board stays after an answer too");
}

#[gpui_kit::test]
fn an_answer_pressed_in_the_card_leaves_the_board_open_with_the_keyboard_in_it(cx: &mut TestAppContext) {
    let opened = board_with_an_ask(cx, 370);
    ChatView::forget_told();
    // Answer reveals this question's choices without sending one.
    popover_kit::click(cx, opened.1, "board-answer-", "board-answer-0");
    popover_kit::click(cx, opened.1, "board-choose-", "board-choose-0-0");
    assert_eq!(ChatView::said_so(), [Input::Answer { ask: 1, choice: Some(0) }], "the card's button told the agent what the Thread's own Allow once tells it");
    // A frame asks whether the person has moved on: the keyboard is where the arrows and the keys of the Board are heard.
    boxes(cx, &opened);
    assert!(board_is_open_over_the_front_tab(cx, &opened), "the Board is open after the answer");
    let keys = cx.update_window(opened.1, |_, window, cx| opened.2.read(cx).overview.as_ref().is_some_and(|overview| overview.focus.is_focused(window))).unwrap();
    assert!(keys, "the keyboard is in the Board and not in the Thread that was answered");
}
