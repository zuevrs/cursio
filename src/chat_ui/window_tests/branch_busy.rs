//! The door of the pane's head that says the branch while a switch of branch runs (b3413): the window tells the Thread, through a source it asks at each frame, that a switch is running in
//! the Thread's folder; the door the head draws (`ChatView::where_door`) is then busy, which the head shows with a mark (`chat-where-busy`) that dims and comes back as Cursor's status bar
//! does, and it is plain again when the switch ends. How far it dims is the look, and no test pins it. No agent runs and no git: the window's answers are told by hand.
//!
//! Mended to the new fact (the owner's A1395): the chain of the bar under the card is gone and the head draws the door, so these tests read what the Thread tells the head, as data.

use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::branch_chip::WhereNow;
use std::cell::Cell;
use std::rc::Rc;

#[gpui_kit::test]
fn the_door_that_says_the_branch_is_busy_while_a_switch_runs_and_plain_when_the_switch_ends(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = slash_window(cx, vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }]);
    let running = Rc::new(Cell::new(false));
    let asked = running.clone();
    view.update(cx, |view, _| {
        view.set_where_source(Rc::new(|_: &gpui_kit::App| Some(WhereNow { branch: Some("main".into()), worktree: false })));
        view.set_switching_source(Rc::new(move |_: &gpui_kit::App| asked.get()));
    });
    let busy = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).where_door(cx).map(|door| door.busy));
    assert_eq!(busy(cx), Some(false), "the door is there and nothing runs: it is plain");
    running.set(true);
    assert_eq!(busy(cx), Some(true), "a switch runs in the folder: the door says so and stays where it was");
    running.set(false);
    assert_eq!(busy(cx), Some(false), "the switch ended: the door is plain again");
}

#[gpui_kit::test]
fn a_thread_that_was_never_told_of_a_switch_never_has_the_mark(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = slash_window(cx, vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }]);
    view.update(cx, |view, _| view.set_where_source(Rc::new(|_: &gpui_kit::App| Some(WhereNow { branch: Some("dev".into()), worktree: false }))));
    assert_eq!(cx.update(|cx| view.read(cx).where_door(cx).map(|door| door.busy)), Some(false));
}
