//! The card that a tab of the strip shows while it is rested on goes when the question of a close opens (`bar.rs`, as it goes when a menu opens, `tab_menu_card_tests.rs`): the person rests on the
//! chip, reaches for its cross and presses it, and the pointer never moves, so nothing but the chip's own frame can take the card away; it would stand over the question, over its words and
//! its `Cancel`.

use super::*;
use crate::config::{StripAt, TabsLayout};
use crate::probe;
use crate::workspace::tab_menu_card_tests::{center_of, move_to, render_frame};

#[gpui_kit::test]
fn the_card_of_a_chip_is_gone_in_the_frame_that_the_question_of_its_close_opens(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Horizontal;
        ws.config.strip_at = StripAt::Top;
        for n in 0..4 {
            tab_of(&mut ws, &[FIRST + 20 + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    render_frame(handle, cx);
    // The agent of the third tab is at work, so that closing it asks.
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let terminal = ws.panes[&(FIRST + 22)].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.status = Some(status(AgentState::Working)));
            cx.notify();
        })
    });
    render_frame(handle, cx);

    // The pointer rests on the chip past the delay of its card.
    move_to(handle, center_of("tab-2"), cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(probe::drawn_of("tab-card-2").is_some(), "resting on the chip brings its card; seen:\n{}", probe::all());

    // Its cross asks, and the pointer stays where it is.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.request_close_tab_with(2, false, window, cx))).expect("the window is open");
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(cx.read(|cx| view.read(cx).close_ask.is_open()), "the close asks first");
    assert!(probe::drawn_of("close-ask").is_some(), "the question is drawn");
    assert!(probe::drawn_of("tab-card-2").is_none(), "the card of the chip is gone, for it would lie over the question");
    // Time passing with the pointer at rest brings nothing back over the question.
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    render_frame(handle, cx);
    assert!(probe::drawn_of("tab-card-2").is_none(), "and none comes while the question is up");
}
