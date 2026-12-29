//! The decision of a Thread, pressed in its card on the Board (build6_board_lanes, S6): each offer of the ask is a button of the card, and a
//! press is the Thread's own answer (`ChatView::answer_from_board` calls what the buttons of the Thread's own card call), so the agent is
//! told what its own card would tell it, and the card goes where the agent's state puts it once it has taken the answer. A card that cannot
//! be pressed (an agent that is not in the window) keeps its `Open`, in the one place that says it (`Workspace::board_choose`); a Terminal agent's
//! decision is pressed in its card too, and goes to the shell (a Terminal agent's decision pressed in the card, build6_board_decide).

use super::height_tests::window_with_threads;
use super::lanes_tests::{boxes, described};
use super::names_tests::{Opened, attach_seen_tab, open, pane_info, status_of};
use super::*;
use crate::chat::{Event, How, Input};
use crate::chat_ui::ChatView;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

/// A window of the Board with one Thread that asks leave to run a command, in the pane `pane`.
fn board_with_an_ask(cx: &mut TestAppContext, pane: PaneId) -> Opened {
    let opened = window_with_threads(cx, (1440.0, 900.0), pane, 1, 0);
    open(cx, &opened);
    boxes(cx, &opened);
    opened
}

/// What the Thread told its agent after the button `at` of the card of tab 0 was pressed, as a mouse presses it.
fn pressed(cx: &mut TestAppContext, opened: &Opened, at: usize) -> Vec<Input> {
    ChatView::forget_told();
    // Answer reveals this question's choices without sending one.
    popover_kit::click(cx, opened.1, "board-answer-", "board-answer-0");
    popover_kit::click(cx, opened.1, "board-choose-", &format!("board-choose-0-{at}"));
    ChatView::said_so()
}

/// The agent of `pane` takes what it was told: its ask is answered with `label`, it is done, and the person has seen it.
fn agent_took_it(cx: &mut TestAppContext, (_, _, workspace): &Opened, pane: PaneId, label: &str, ok: bool) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Answered { id: 1, label: Some(label.to_string()), ok }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }], cx);
            terminal.status = Some(status_of(AgentState::Done, "done", "run the tests", 99));
            cx.notify();
        })
    });
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            if let Some(pane) = ws.panes.get_mut(&pane) {
                pane.attention = false;
            }
        })
    });
    cx.run_until_parked();
}

/// One button, pressed: the Thread tells its agent the answer its own button tells (`sent`, the offer it names), once and nothing else, and
/// when the agent has taken it the card is in Done with no decision left in it.
fn the_thread_answers_itself(cx: &mut TestAppContext, pane: PaneId, at: usize, sent: usize, label: &str, ok: bool) {
    let opened = board_with_an_ask(cx, pane);
    let words = described(cx, &opened);
    // MENDED to the new fact (build157, item 8): the lane that holds an agent at work is Working, here and in the next pin.
    assert!(words.lines().any(|line| line == "overview trays: Needs you [0] | Working [] | Done []"), "the card that asks is in the first lane: {words}");
    let said = pressed(cx, &opened, at);
    assert_eq!(said, [Input::Answer { ask: 1, choice: Some(sent) }], "the Thread answered as its own button `{label}` does");
    // The agent takes the answer: the card leaves the lane of what asks for the lane of what is done, and its decision is gone.
    agent_took_it(cx, &opened, pane, label, ok);
    let words = described(cx, &opened);
    assert!(words.lines().any(|line| line == "overview trays: Needs you [] | Working [] | Done [0]"), "{words}");
    let drawn = popover_kit::spots(cx, opened.1, "board-choose-");
    assert!(drawn.is_empty(), "nothing is left to decide in the card: {:?}", drawn.keys());
}

#[gpui_kit::test]
fn allow_once_pressed_in_the_card_is_what_the_threads_own_allow_tells_its_agent(cx: &mut TestAppContext) {
    the_thread_answers_itself(cx, 320, 0, 0, "Allow once", true);
}

#[gpui_kit::test]
fn always_allow_pressed_in_the_card_is_what_the_threads_own_always_tells_its_agent(cx: &mut TestAppContext) {
    // The offers of this stand-in carry no `allow_always` kind of their own, so the Thread's own `Always allow` is Cursio's: it tells the
    // agent the plain allow (offer 0) and keeps the allowance for the tool. The card's second button is that very act.
    the_thread_answers_itself(cx, 330, 1, 0, "Allow always", true);
}

#[gpui_kit::test]
fn reject_pressed_in_the_card_is_what_the_threads_own_reject_tells_its_agent(cx: &mut TestAppContext) {
    the_thread_answers_itself(cx, 340, 2, 2, "Reject", false);
}

#[gpui_kit::test]
fn an_offer_that_no_agent_in_the_window_can_take_opens_the_tab_as_ever(cx: &mut TestAppContext) {
    // a Terminal agent's decision pressed in the card (build6_board_decide): the old pin said a Terminal agent's offer opens the tab; it goes to
    // the shell now, and what opens the tab is what no agent in the window can take.
    // A pane that is not in the window (the card's agent went away between the frame and the press) and a Thread that asks nothing: pressing
    // an offer of either opens the tab, as every offer that cannot be pressed from here does. A Terminal agent that is in the window is not
    // this case since the Board sends its press to the shell (`trays_board_answer_tests.rs`).
    let opened = crate::workspace::popover_kit::window(cx, |window, cx| {
        let mut ws = super::names_tests::quiet_workspace(window, cx);
        let waits = pane_info(350, "claude", Some(status_of(AgentState::Waiting, "Needs approval: Run cargo test", "Run the tests", 350)));
        attach_seen_tab(&mut ws, &waits, Some("terminal agent"), window, cx);
        let idle = pane_info(351, "claude", Some(status_of(AgentState::Working, "Working", "Run the tests", 351)));
        attach_seen_tab(&mut ws, &idle, Some("other"), window, cx);
        ws.active = 1;
        ws
    });
    open(cx, &opened);
    ChatView::forget_told();
    // a Terminal agent's offer for a pane that is gone, and a Thread's offer for a pane that has no Thread in it (a Thread that is there and asks
    // nothing now is another case: the card says so and the Board stays, `board_ask_checks_tests.rs`)
    for (ix, pane, thread) in [(0, 999, false), (0, 350, true)] {
        opened.2.update(cx, |ws, _| ws.active = 1);
        let pressed = Pressed { option: 0, risk: crate::waiting::Risk::Allow, label: "Yes".to_string(), thread, ask: thread.then_some(1) };
        opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.board_choose(ix, Some(pane), &pressed, window, cx))).expect("the window is open");
        assert_eq!(opened.2.read_with(cx, |ws, _| ws.active), 0, "the press on the card took the person to its tab");
    }
    assert!(ChatView::said_so().is_empty(), "and nothing was told to any agent");
}
