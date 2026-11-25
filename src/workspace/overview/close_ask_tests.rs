//! The card that closing a tab asks while an agent of it works or waits (`close_ask.rs`), raised from a card of the Board by a middle click (`close_card`): the Board stays under it, as it stays
//! under the question of a task (`form_over.rs`), and goes on after each answer the way that answer is meant. `Cancel` (its button, Esc) gives the keyboard back to the Board, so its keys work at
//! once; `Close` takes the tab away and leaves the Board standing, with the tab now in front as its front and its keys on a card that is still there; `Go to pane` is the person leaving the Board
//! for the pane that wants them. The fault this pins: the card took the keyboard, the Board read that as the person having moved on, and the Board went the moment the card came up. Real windows of
//! GPUI's test platform, plain panes that say how they stand (no program starts).

use super::trays::names_tests::{Opened, attach_seen_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::wire::AgentState;
use crate::workspace::close_ask::Answer;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// Pane numbers that no other test gives a pane.
const FIRST: PaneId = 8800;

/// A window of three tabs, each of one agent, the one at `front` in front: the agent of the middle tab waits for an answer, the other two have finished and were looked at.
fn window_of_three(cx: &mut TestAppContext, front: usize) -> Opened {
    popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, state) in [AgentState::Done, AgentState::Waiting, AgentState::Done].into_iter().enumerate() {
            let words = if matches!(state, AgentState::Waiting) { "Needs approval: Run cargo test" } else { "Finished" };
            let info = pane_info(FIRST + n as PaneId, "claude", Some(status_of(state, words, "a task", 1)));
            attach_seen_tab(&mut ws, &info, Some(&format!("tab {n}")), window, cx);
        }
        ws.active = front;
        ws
    })
}

/// The same with the Board open over the tab in front, and the frames that settle it drawn before anything is pressed.
fn board_over_three(cx: &mut TestAppContext, front: usize) -> Opened {
    let opened = window_of_three(cx, front);
    open(cx, &opened);
    popover_kit::spots(cx, opened.1, "overview-");
    opened
}

/// What the window stands as, read between two frames.
#[derive(Debug, PartialEq)]
struct Seen {
    /// The Board is open.
    overview: bool,
    /// The card of the question is up.
    asking: bool,
    /// The keyboard is the Board's, or something drawn inside it.
    keyboard: bool,
    /// The pane in front has the keyboard.
    in_pane: bool,
    /// The tab that the Board takes for the one in front, and the card that its keys are on, while it is open.
    front: Option<usize>,
    cursor: Option<usize>,
    /// The tab in front, and how many tabs there are.
    active: usize,
    tabs: usize,
}

fn seen(cx: &mut TestAppContext, (_, handle, workspace): &Opened) -> Seen {
    handle
        .update(cx, |_, window, cx| {
            let ws = workspace.read(cx);
            let overview = ws.overview.as_ref();
            Seen {
                overview: overview.is_some(),
                asking: ws.close_ask.is_open(),
                keyboard: overview.is_some_and(|overview| overview.focus.contains_focused(window, cx)),
                in_pane: ws.focused_pane().is_some_and(|pane| pane.focus_handle(cx).is_focused(window)),
                front: overview.map(|overview| overview.front),
                cursor: overview.map(|overview| overview.cursor),
                active: ws.active,
                tabs: ws.tabs.len(),
            }
        })
        .expect("the window is open")
}

/// Frames are drawn, as they are while a person looks: before each the Board asks whether the person has moved on.
fn frames(cx: &mut TestAppContext, (_, handle, _): &Opened, count: usize) {
    cx.update_window(*handle, |_, window, cx| {
        for _ in 0..count {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
}

/// A middle click on the card of the tab at `ix`, as the card hears it.
fn middle_click(cx: &mut TestAppContext, (_, handle, workspace): &Opened, ix: usize) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_card(ix, false, window, cx))).expect("the window is open");
}

/// The question is answered, as its button, Esc and Return answer it.
fn answer(cx: &mut TestAppContext, (_, handle, workspace): &Opened, answer: Answer) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.answer_close_ask(answer, window, cx))).expect("the window is open");
}

/// A key, as the keyboard sends it to what has it.
fn press(cx: &mut TestAppContext, (_, handle, _): &Opened, key: &str) {
    cx.update_window(*handle, |_, window, cx| window.press(key, cx)).expect("the window is open");
}

/// The Board over three tabs, the card of the middle tab asked for with a middle click and drawn for two frames.
fn card_over_the_board(cx: &mut TestAppContext, front: usize) -> Opened {
    let opened = board_over_three(cx, front);
    middle_click(cx, &opened, 1);
    frames(cx, &opened, 2);
    opened
}

#[gpui_kit::test]
fn a_middle_click_on_the_card_of_an_agent_that_waits_raises_the_card_and_the_board_stays_under_it(cx: &mut TestAppContext) {
    let opened = card_over_the_board(cx, 0);
    let up = seen(cx, &opened);
    assert!(up.asking, "the card is up: {up:?}");
    assert!(up.overview, "the Board is not put away by it: {up:?}");
    assert_eq!((up.tabs, up.active, up.cursor), (3, 0, Some(0)), "nothing was closed and nothing moved: {up:?}");
    // What the person sees: the card, and the Board under it.
    let card = popover_kit::drawn(cx, opened.1, "close-ask");
    assert!(card.iter().any(|name| name == "close-ask-close"), "the answers of the card are drawn: {card:?}");
    let board = popover_kit::drawn(cx, opened.1, "overview-card-");
    assert!(board.iter().any(|name| name == "overview-card-1"), "the cards of the Board are drawn under it: {board:?}");
}

#[gpui_kit::test]
fn cancel_and_escape_put_away_only_the_card_and_the_board_has_the_keyboard_and_its_keys_at_once(cx: &mut TestAppContext) {
    let opened = card_over_the_board(cx, 0);
    let up = seen(cx, &opened);
    assert!(up.asking && up.overview, "the premise: the card is up and the Board is under it: {up:?}");
    answer(cx, &opened, Answer::Cancel);
    frames(cx, &opened, 2);
    let after = seen(cx, &opened);
    assert!(!after.asking, "the card is gone: {after:?}");
    assert!(after.overview, "the Board is not: {after:?}");
    assert!(after.keyboard && !after.in_pane, "the keyboard is the Board's and not the pane's: {after:?}");
    assert_eq!((after.tabs, after.active, after.cursor), (3, 0, Some(0)), "nothing was closed and the keys are on the card they were on: {after:?}");
    // An arrow moves the keys on the Board, with no click in between.
    press(cx, &opened, "down");
    let moved = seen(cx, &opened);
    assert!(moved.overview, "{moved:?}");
    assert_ne!(moved.cursor, Some(0), "an arrow key moves the card the keys are on: {moved:?}");

    // Escape is the same answer, and it is the card's and not the Board's: the Board is still there after it.
    middle_click(cx, &opened, 1);
    frames(cx, &opened, 2);
    let again = seen(cx, &opened);
    assert!(again.asking && again.overview, "asked again, with the Board under the card: {again:?}");
    press(cx, &opened, "escape");
    frames(cx, &opened, 2);
    let escaped = seen(cx, &opened);
    assert!(!escaped.asking, "Escape put the card away: {escaped:?}");
    assert!(escaped.overview && escaped.keyboard && !escaped.in_pane, "and only the card: {escaped:?}");
    // The Board still has Escape for itself: with no card over it, it goes.
    press(cx, &opened, "escape");
    frames(cx, &opened, 2);
    assert!(!seen(cx, &opened).overview, "Escape on the Board puts the Board away");
}

#[gpui_kit::test]
fn close_takes_the_tab_away_and_the_board_stays_with_the_tab_in_front_and_its_keys_on_a_card_that_is_there(cx: &mut TestAppContext) {
    // The tab that is closed is behind the one in front, is the one in front, and is before it: the tab in front changes in the last two.
    for (front, cursor) in [(0, 0), (1, 1), (2, 1)] {
        let opened = card_over_the_board(cx, front);
        assert!(seen(cx, &opened).overview, "the premise, with the Board over tab {front}: the Board is up under the card");
        answer(cx, &opened, Answer::Close);
        frames(cx, &opened, 2);
        let after = seen(cx, &opened);
        assert_eq!(after.tabs, 2, "the tab is closed, with the Board over tab {front}: {after:?}");
        assert!(!after.asking, "and the card is gone: {after:?}");
        assert!(after.overview, "the Board stays: {after:?}");
        assert_eq!(after.front, Some(after.active), "its front is the tab that is in front now, or it reads as left: {after:?}");
        assert_eq!(after.cursor, Some(cursor), "its keys are on the card that is the same one still, or the next: {after:?}");
        assert!(after.keyboard && !after.in_pane, "and the keyboard is the Board's: {after:?}");
        let cards = popover_kit::drawn(cx, opened.1, "overview-card-");
        assert!(cards.contains(&format!("overview-card-{cursor}")), "the card that the keys are on is drawn: {cards:?}");
        assert!(!cards.iter().any(|name| name == "overview-card-2"), "and there are two cards, not three: {cards:?}");
        drop(opened);
    }
}

#[gpui_kit::test]
fn go_to_pane_puts_the_board_away_and_the_tab_of_the_card_is_in_front_with_the_pane_that_waits_holding_the_keyboard(cx: &mut TestAppContext) {
    // The tab of the card is behind the one in front, and is the one in front.
    for front in [0, 1] {
        let opened = card_over_the_board(cx, front);
        assert!(seen(cx, &opened).overview, "the premise, with the Board over tab {front}: the Board is up under the card");
        answer(cx, &opened, Answer::Go);
        frames(cx, &opened, 2);
        let after = seen(cx, &opened);
        assert!(!after.overview, "the Board is over, with it over tab {front}: {after:?}");
        assert!(!after.asking, "and the card is gone: {after:?}");
        assert_eq!((after.active, after.tabs), (1, 3), "the tab of the card is in front and nothing was closed: {after:?}");
        assert!(after.in_pane, "the pane that waits has the keyboard: {after:?}");
        drop(opened);
    }
}

/// Where no Board is open the question is as it was: put away without an answer, it gives the keyboard to the pane in front.
#[gpui_kit::test]
fn with_no_board_the_card_gives_the_keyboard_to_the_pane_in_front_when_it_is_put_away_as_it_always_did(cx: &mut TestAppContext) {
    let opened = window_of_three(cx, 0);
    let (_, handle, workspace) = &opened;
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.request_close_tab_with(1, false, window, cx))).expect("the window is open");
    frames(cx, &opened, 2);
    let up = seen(cx, &opened);
    assert!(up.asking && !up.overview, "the card is up and there is no Board: {up:?}");
    answer(cx, &opened, Answer::Cancel);
    frames(cx, &opened, 2);
    let after = seen(cx, &opened);
    assert!(!after.asking && !after.overview, "{after:?}");
    assert!(after.in_pane, "the keyboard is in the pane in front: {after:?}");
    assert_eq!((after.active, after.tabs), (0, 3), "{after:?}");
}
