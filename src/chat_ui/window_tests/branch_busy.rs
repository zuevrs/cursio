//! The chip that says the branch while a switch of branch runs (b3413): the window tells the Thread, through a source it asks at each frame, that a switch is running in the Thread's folder; the
//! chip is then drawn with a mark that says so (`chat-where-busy`) and dims and comes back as Cursor's status bar does, and it is plain again when the switch ends. How far it dims is the look, and
//! no test pins it. No agent runs and no git: the window's answers are told by hand.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::menus_and_slash::{names_with, slash_window};
use super::*;
use crate::chat_ui::branch_chip::WhereNow;
use std::cell::Cell;
use std::rc::Rc;

/// The window 900 by 700, drawn until it settles, and the boxes of what is named in it.
fn drawn(window: &mut Window, cx: &mut App) -> Boxes {
    window.resize(gpui_kit::size(px(900.0), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

#[gpui_kit::test]
fn the_chip_that_says_the_branch_has_a_mark_while_a_switch_runs_and_loses_it_when_the_switch_ends(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }]);
    let running = Rc::new(Cell::new(false));
    let asked = running.clone();
    view.update(cx, |view, _| {
        view.set_where_source(Rc::new(|_: &gpui_kit::App| Some(WhereNow { branch: Some("main".into()), worktree: false })));
        view.set_switching_source(Rc::new(move |_: &gpui_kit::App| asked.get()));
    });
    let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx)).unwrap();
    assert!(boxes.contains_key("chat-where"), "the chip is there: {:?}", names_with(&boxes, "chat-"));
    assert!(!boxes.contains_key("chat-where-busy"), "nothing runs: the chip is plain: {:?}", names_with(&boxes, "chat-"));

    running.set(true);
    view.update(cx, |_, cx| cx.notify());
    let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx)).unwrap();
    assert!(boxes.contains_key("chat-where"), "the chip stays where it was while the switch runs: {:?}", names_with(&boxes, "chat-"));
    assert!(boxes.contains_key("chat-where-busy"), "a switch runs in the folder: the chip says so: {:?}", names_with(&boxes, "chat-"));

    running.set(false);
    view.update(cx, |_, cx| cx.notify());
    let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx)).unwrap();
    assert!(boxes.contains_key("chat-where"), "the chip is there when it ends: {:?}", names_with(&boxes, "chat-"));
    assert!(!boxes.contains_key("chat-where-busy"), "the switch ended: the chip is plain again: {:?}", names_with(&boxes, "chat-"));
}

#[gpui_kit::test]
fn a_thread_that_was_never_told_of_a_switch_never_has_the_mark(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }]);
    view.update(cx, |view, _| view.set_where_source(Rc::new(|_: &gpui_kit::App| Some(WhereNow { branch: Some("dev".into()), worktree: false }))));
    let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx)).unwrap();
    assert!(boxes.contains_key("chat-where") && !boxes.contains_key("chat-where-busy"), "{:?}", names_with(&boxes, "chat-"));
}
