//! How high a card is (build6_board_lanes, S6): `Build` says it for the layout of the lanes, the keys and the drawing; a card that asks with
//! something to press has its decision under its foot, as high as it was counted; and a lane of such cards, longer than the window,
//! scrolls down and back to where it was. The window tests hold real Threads (stand-in programs that tell what an agent tells, nothing is
//! started) that ask leave to run a command with three offers.

use super::height::Build;
use super::lanes_tests::{boxes, inside, lane_scrolled, press, scroll_lane};
use super::names_tests::{Opened, attach_seen_tab, open, pane_info, status_of};
use super::says::Asked;
use super::*;
use crate::wire::AgentState;
use crate::workspace::overview::answer_tests::{asks, told};
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

fn asked(body: &[&str], options: &[&str]) -> Asked {
    Asked { body: body.iter().map(|line| line.to_string()).collect(), options: crate::waiting::choices(options), thread: true, number: Some(1) }
}

#[test]
fn expanding_an_ask_never_expands_a_replacement_or_another_panes_question() {
    let mut inbox = Inbox::default();
    let first = asked(&["run"], &["allow", "deny"]);
    inbox.expanded.insert(1, first.clone());
    assert!(inbox.expanded(Some(1), &first));
    assert!(!inbox.expanded(Some(2), &first));
    assert!(!inbox.expanded(Some(1), &Asked { number: Some(2), ..first.clone() }));
    assert!(!inbox.expanded(Some(1), &asked(&["other"], &["allow", "deny"])));
}

#[test]
fn a_card_that_asks_with_something_to_press_has_its_decision_under_its_foot_and_any_other_card_is_one_height() {
    let ask = asked(&["$ cargo test --release"], &["Allow once", "Always allow", "Reject"]);
    let inner = card_inner_w(320.0, false);
    let deciding = Build { kid: false, asked: Some(&ask), inner_w: inner };
    assert!(deciding.decides());
    assert_eq!(deciding.rest(), REST_H + open_room(&ask, inner), "the card and the room of its decision");
    assert!(deciding.rest() > REST_H + 100.0, "with its command and its buttons under the foot: {}", deciding.rest());
    // A card whose agent only says that it waits has nothing to press: it is a card like any other, as high as one is.
    let waits = Asked { options: Vec::new(), ..ask.clone() };
    let quiet = Build { kid: false, asked: Some(&waits), inner_w: inner };
    assert!(!quiet.decides());
    assert_eq!(quiet.rest(), REST_H);
    // A card that asks nothing is as high as a card is: there is no other height for the pointer to open it to.
    let none = Build { kid: false, asked: None, inner_w: inner };
    assert_eq!(none.rest(), REST_H);
    // A card under a head is smaller, and has its decision under it when it asks.
    let kid = Build { kid: true, asked: Some(&ask), inner_w: card_inner_w(320.0, true) };
    assert!(kid.decides());
    assert_eq!(kid.rest(), KID_REST_H + open_room(&ask, card_inner_w(320.0, true)));
    assert_eq!(Build { asked: None, ..kid }.rest(), KID_REST_H);
}

/// The first pane of a window of Threads, and what it takes to find the panes of one test: each test has its own, since what a Thread has
/// written is kept by the whole test process under its pane.
const FIRST: PaneId = 300;

/// A window of the Board with a Thread in each tab, named `agent N`: the first `asking` of them ask leave to run a command (with three offers)
/// and the next `working` work. Their panes are `first` and on. The tabs are seen, so that each card is in the lane of its own state.
pub(super) fn window_with_threads(cx: &mut TestAppContext, (width, height): (f32, f32), first: PaneId, asking: usize, working: usize) -> Opened {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| {
                let mut ws = super::names_tests::quiet_workspace(window, cx);
                for at in 0..asking + working {
                    let pane = first + at as PaneId;
                    let state = if at < asking { AgentState::Waiting } else { AgentState::Working };
                    let info = pane_info(pane, "claude", Some(status_of(state, "cargo test", "run the tests", pane as u64)));
                    attach_seen_tab(&mut ws, &info, Some(&format!("agent {at}")), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    for at in 0..asking + working {
        let pane = first + at as PaneId;
        let terminal = cx.update(|cx| view.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| {
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&told(pane), cx);
                if at < asking {
                    terminal.hears(&asks(), cx);
                }
                cx.notify();
            })
        });
    }
    cx.run_until_parked();
    crate::chat_ui::ChatView::forget_told();
    (guard, handle, view)
}

/// The tabs of each lane and how high the layout counts each card of it, for a window `width` wide.
fn counted(cx: &mut TestAppContext, (_, _, workspace): &Opened, width: f32) -> ([Vec<usize>; LANES], [Vec<f32>; LANES]) {
    workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let laid = ws.board_layout(&agents, cx);
        let lanes = lanes_of(&laid.by_col);
        let heights = ws.lane_heights(&lanes, &laid, &agents, board_row(width).0, cx);
        (lanes, heights)
    })
}

#[gpui_kit::test]
fn a_card_that_asks_has_its_decision_in_it_and_is_as_high_as_the_layout_counted_it(cx: &mut TestAppContext) {
    // Two Threads ask leave to run a command, and one works.
    let opened = window_with_threads(cx, (1440.0, 900.0), FIRST, 2, 1);
    open(cx, &opened);
    // Inline decisions open explicitly. Both the layout and the buttons follow that choice.
    assert!(popover_kit::spots(cx, opened.1, "board-choose-").is_empty());
    for ix in [0, 1] {
        popover_kit::click(cx, opened.1, "board-answer-", &format!("board-answer-{ix}"));
    }
    let drawn = boxes(cx, &opened);
    let buttons = popover_kit::spots(cx, opened.1, "board-choose-");
    let (lanes, heights) = counted(cx, &opened, 1440.0);
    assert_eq!((lanes[0].len(), lanes[1].len(), lanes[2].len()), (2, 1, 0), "two cards ask, one works: {lanes:?}");
    // Each card is as high as it was counted, the cards that ask with their decision and the card that works without.
    for (slot, members) in lanes.iter().enumerate() {
        for (at, &ix) in members.iter().enumerate() {
            let card = drawn[&format!("overview-card-{ix}")];
            assert!((card[3] - heights[slot][at]).abs() < 0.5, "card {ix} is {} high and was counted {}", card[3], heights[slot][at]);
        }
    }
    assert!(heights[0].iter().all(|&height| height > REST_H + 80.0), "the cards that ask have their decision in them: {:?}", heights[0]);
    assert_eq!(heights[1], [REST_H], "the card that works has none");
    // The decision is in the card, as three buttons inside its padding: Allow once, Always allow and Reject.
    for &ix in &lanes[0] {
        let card = drawn[&format!("overview-card-{ix}")];
        for at in 0..3 {
            let button = buttons[&format!("board-choose-{ix}-{at}")];
            assert!(button[1] >= card[1] && button[1] + button[3] <= card[1] + card[3] - CARD_PAD + 0.5, "button {at} of card {ix} is in the card: {button:?} in {card:?}");
            assert!(button[0] >= card[0] && button[0] + button[2] <= card[0] + card[2] + 0.5, "and not past its side: {button:?} in {card:?}");
        }
    }
    assert!(buttons.keys().all(|name| !name.starts_with(&format!("board-choose-{}-", lanes[1][0]))), "the card that works has no decision");
    // The keys count the card as it is drawn, so that the top and the bottom of it are the box it has.
    opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let laid = ws.board_layout(&agents, cx);
        for &ix in &lanes[0] {
            let (slot, top, bottom, _) = ws.lane_place(ix, &lanes_of(&laid.by_col), &laid, &agents, 1440.0, cx).expect("a card of a lane");
            let card = drawn[&format!("overview-card-{ix}")];
            assert_eq!(slot, 0);
            assert!((bottom - top - card[3]).abs() < 0.5, "the keys count {} high, the card is {}", bottom - top, card[3]);
        }
    });
}

#[gpui_kit::test]
fn a_lane_of_five_asks_scrolls_down_and_back_and_the_first_card_is_where_it_was(cx: &mut TestAppContext) {
    let opened = window_with_threads(cx, (1440.0, 700.0), FIRST + 10, 5, 0);
    open(cx, &opened);
    // Open the five decisions before exercising the long lane. The test scrolls
    // through offscreen cards, so expand them directly by their question identity.
    opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        for pane in FIRST + 10..FIRST + 15 {
            let ask = ws.card_ask_of(pane, &agents, cx).unwrap();
            ws.overview.as_mut().unwrap().inbox.expanded.insert(pane, ask);
        }
        cx.notify();
    });
    let at_rest = boxes(cx, &opened);
    let (lanes, heights) = counted(cx, &opened, 1440.0);
    let needs = lane_column(0).probe_name();
    let well = at_rest[needs];
    let total = lane_content_h(&heights[0]);
    assert_eq!(lanes[0].len(), 5);
    assert!(total > well[3] + 300.0, "five cards that ask are longer than the window: {total} in {well:?}");
    let name = |ix: usize| format!("overview-card-{ix}");
    let first = at_rest[&name(lanes[0][0])];
    assert!(!at_rest.contains_key(&name(lanes[0][4])), "the fifth card is far below the window and is not built");
    // Where card `at` of the lane is counted to be when the lane is `down` points down.
    let counted_top = |at: usize, down: f32| well[1] + CARD_GAP_Y + heights[0][..at].iter().map(|height| height + CARD_GAP_Y).sum::<f32>() - down;
    // Half way, whatever cards are built are where they were counted (the room kept around the view builds most of five cards here).
    scroll_lane(cx, &opened, 0, 450.0);
    let middle = boxes(cx, &opened);
    let built: Vec<usize> = (0..5).filter(|&at| middle.contains_key(&name(lanes[0][at]))).collect();
    assert!(built.len() >= 2, "the cards in sight are built: {built:?}");
    for &at in &built {
        let card = middle[&name(lanes[0][at])];
        assert!((card[1] - counted_top(at, 450.0)).abs() < 1.0, "card {at} is at {} and was counted at {}", card[1], counted_top(at, 450.0));
        assert!((card[3] - heights[0][at]).abs() < 0.5);
    }
    // To the end of the lane: the last card is in its place, with the room of the lane under it.
    let end_of_it = total - well[3];
    scroll_lane(cx, &opened, 0, end_of_it + 500.0);
    let end = boxes(cx, &opened);
    assert!((lane_scrolled(cx, &opened, 0) - end_of_it).abs() < 1.0, "a lane is not taken past its end: {}", lane_scrolled(cx, &opened, 0));
    let last = end[&name(lanes[0][4])];
    assert!((last[1] - counted_top(4, end_of_it)).abs() < 1.0 && last[1] + last[3] + TRAY_PAD <= well[1] + well[3] + 1.0, "{last:?} in {well:?}");
    assert!(!end.contains_key(&name(lanes[0][0])), "the first card is far above the view and is not built at the end of the lane");
    // And back up: the first card is where it was.
    scroll_lane(cx, &opened, 0, 0.0);
    let back = boxes(cx, &opened);
    assert_eq!(back[&name(lanes[0][0])], first, "the first card is where it was");
    assert!(!back.contains_key(&name(lanes[0][4])), "the last is out of sight again");
    // The keys go down the lane through its cards: the last is in sight when they come to it.
    for _ in 0..4 {
        press(cx, &opened, "down");
    }
    let keyed = boxes(cx, &opened);
    assert!(inside(keyed[&name(lanes[0][4])], keyed[needs]), "{:?} in {:?}", keyed[&name(lanes[0][4])], keyed[needs]);
}
