//! A row of an earlier session carried over a pane (`session_drop`), through the real input path: the pane takes it and the session goes back there, in the
//! pane's place, with no tab opened; a pane that has something running is not ended for it and says so; a session that a pane already holds is brought to the
//! front. The window is the Sessions panel's own (`panel`), and no agent is started: a pane only records the line that was typed into it.

use super::session_archive_tests::{panel, past};
use super::*;
use crate::workspace::door_tests::tab_of;
use crate::workspace::popover_kit::spots;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

const ID: &str = "d0000004-bbbb-4ccc-8ddd-000000000004";

fn mouse(cx: &mut TestAppContext, handle: AnyWindowHandle, input: gpui_kit::PlatformInput) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(input, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The button goes down on a place, as the mouse makes it.
fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    let event = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
    mouse(cx, handle, gpui_kit::PlatformInput::MouseDown(event));
}

/// The pointer goes to a place with the button down, and a frame is drawn there.
fn drag_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    let event = gpui_kit::MouseMoveEvent { position, pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: gpui_kit::Modifiers::none() };
    mouse(cx, handle, gpui_kit::PlatformInput::MouseMove(event));
}

/// The button is let go at a place.
fn let_go(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    let event = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
    mouse(cx, handle, gpui_kit::PlatformInput::MouseUp(event));
    cx.run_until_parked();
}

/// The middle of the control `name` as it was drawn.
fn middle(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) -> (f32, f32) {
    let all = spots(cx, handle, prefix);
    let [x, y, w, h] = *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()));
    (x + w / 2.0, y + h / 2.0)
}

/// The row is taken and carried a little way: the carry has begun.
fn pick_up_row(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let start = middle(cx, handle, "session-earlier-", "session-earlier-0");
    press_at(cx, handle, start);
    drag_to(cx, handle, (start.0 + 6.0, start.1 + 6.0));
    drag_to(cx, handle, (start.0 + 9.0, start.1 + 9.0));
}

/// What the window has of its tabs: how many, the one in front, and the pane that has the keyboard in it.
fn where_it_is(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (usize, usize, PaneId) {
    cx.update(|cx| {
        let ws = view.read(cx);
        (ws.tabs.len(), ws.active, ws.tabs[ws.active].focused)
    })
}

fn the_window(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let mut session = past(ID, "Fix the loader", 5);
    session.cwd = std::env::temp_dir();
    panel(cx, 244.0, vec![session])
}

/// The line that a pane was started with, as it was recorded.
fn started_with(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| view.read(cx).panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string())
}

#[gpui_kit::test]
fn a_row_let_go_over_a_pane_goes_back_to_its_session_in_that_pane_and_opens_no_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_window(cx);
    assert_eq!(where_it_is(cx, &view), (1, 0, 1));
    assert!(spots(cx, handle, "session-drop-").is_empty(), "no pane takes a drop while nothing is carried");

    pick_up_row(cx, handle);
    assert!(cx.update(|cx| view.read(cx).files.card.carrying_session), "the row is carried");
    let over = middle(cx, handle, "session-drop-", "session-drop-1");
    drag_to(cx, handle, over);
    let_go(cx, handle, over);

    let (tabs, active, pane) = where_it_is(cx, &view);
    assert_eq!((tabs, active), (1, 0), "no tab was opened for the session");
    assert_ne!(pane, 1, "the pane that the row was let go over was replaced");
    assert!(cx.update(|cx| !view.read(cx).panes.contains_key(&1)), "the old pane is gone");
    // A press on a row of an agent that has a chat form goes back to the Thread since `fix419`, and a drop takes the route of a press.
    let thread_line = crate::agents::with_chat_tools(&sessions::Product::Claude.resume_as_chat(ID).unwrap(), crate::config::ChatTools::Panes);
    assert_eq!(started_with(cx, &view, pane), format!("{thread_line}\r"), "the Thread's own words for going back to it, with the tools a new Thread starts with");
    assert_eq!(cx.update(|cx| view.read(cx).files.card.resumed.clone()), vec![(ID.to_string(), pane)], "the pane holds the session");
    assert!(cx.update(|cx| !view.read(cx).files.card.carrying_session), "nothing is carried any more");
    assert!(spots(cx, handle, "session-drop-").is_empty(), "and no pane takes a drop");
}

#[gpui_kit::test]
fn the_pane_under_the_pointer_shows_the_box_that_says_what_a_drop_does_and_it_is_gone_when_the_pointer_leaves(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_window(cx);
    pick_up_row(cx, handle);
    assert!(spots(cx, handle, "session-drop-box-").is_empty(), "the pointer is over the card of the Sessions, and no pane shows a box, though the pane lies under the card");
    // The card is a float over the panes (his A1089a: a window this narrow keeps the Sessions in the card of the strip, not in a panel beside the panes): the places that it takes are its own.
    let card = middle(cx, handle, "sessions-card", "sessions-card");
    let zone = spots(cx, handle, "session-drop-")["session-drop-1"];
    let over = middle(cx, handle, "session-drop-", "session-drop-1");
    drag_to(cx, handle, over);
    let boxes = spots(cx, handle, "session-drop-box-");
    assert_eq!(boxes.keys().collect::<Vec<_>>(), vec!["session-drop-box-1"], "the pane that the pointer is over shows its box, and no other");
    let [x, y, w, h] = boxes["session-drop-box-1"];
    assert!(x > zone[0] && y > zone[1] && x + w < zone[0] + zone[2] && y + h < zone[1] + zone[3], "the box lies inside the card of the pane: {boxes:?} in {zone:?}");
    // Back over the card: the pane is left, and its box goes.
    drag_to(cx, handle, card);
    assert!(spots(cx, handle, "session-drop-box-").is_empty(), "the pointer left the pane: no box");
    // Back over the pane and let go over the card: the carry ends with no drop, and the next one starts with no box.
    drag_to(cx, handle, over);
    assert_eq!(spots(cx, handle, "session-drop-box-").len(), 1, "the pane shows its box again");
    let_go(cx, handle, card);
    assert!(spots(cx, handle, "session-drop-").is_empty(), "the carry is over: no pane takes a drop and none shows a box");
    pick_up_row(cx, handle);
    assert!(spots(cx, handle, "session-drop-box-").is_empty(), "a new carry shows no box until its pointer is over a pane");
    assert_eq!(where_it_is(cx, &view), (1, 0, 1), "nothing was dropped on the pane");
    assert!(cx.update(|cx| view.read(cx).files.card.resumed.is_empty()), "no session was taken up");
}

#[gpui_kit::test]
fn a_pane_with_something_running_is_not_ended_for_a_row_and_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_window(cx);
    cx.update(|cx| view.read(cx).panes[&1].terminal.clone().update(cx, |terminal, _| terminal.process = Some("claude".to_string())));

    pick_up_row(cx, handle);
    let over = middle(cx, handle, "session-drop-", "session-drop-1");
    drag_to(cx, handle, over);
    let_go(cx, handle, over);

    assert_eq!(where_it_is(cx, &view), (1, 0, 1), "the pane is where it was, and no tab was opened");
    let said = cx.update(|cx| view.read(cx).panes[&1].note.as_ref().map(|note| (note.text.clone(), note.bad)));
    assert_eq!(said, Some((crate::chat_states::NOT_RESUMED_BUSY.to_string(), true)), "the pane says why nothing happened");
    assert!(cx.update(|cx| view.read(cx).files.card.resumed.is_empty()), "no session was taken up");
}

#[gpui_kit::test]
fn a_session_that_another_pane_holds_is_brought_to_the_front_when_its_row_is_let_go_over_a_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_window(cx);
    // The row is taken up while no pane holds the session (a session that a pane holds is no row of the earlier ones); then a second pane takes the
    // session up, and the row is let go.
    pick_up_row(cx, handle);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |ws, cx| {
                tab_of(ws, &[2], "held", window, cx);
                ws.panes[&2].terminal.update(cx, |terminal, _| terminal.resumes(ID.to_string()));
                ws.active = 0;
            })
        })
        .expect("the window is open");
    assert_eq!(where_it_is(cx, &view), (2, 0, 1));

    let over = middle(cx, handle, "session-drop-", "session-drop-1");
    drag_to(cx, handle, over);
    let_go(cx, handle, over);

    assert_eq!(where_it_is(cx, &view), (2, 1, 2), "the pane that holds the session is in front, and the one it was let go over is as it was");
    assert!(cx.update(|cx| view.read(cx).panes.contains_key(&1)));
}

#[gpui_kit::test]
fn the_carry_ends_with_every_other_one_and_the_box_says_what_a_pane_does(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = the_window(cx);
    cx.update(|cx| {
        view.update(cx, |ws, _| {
            ws.files.card.carrying_session = true;
            assert!(ws.put_down_pane(), "a row that is carried is put down with a pane that is");
            assert!(!ws.files.card.carrying_session);
            assert!(!ws.put_down_pane(), "and nothing is put down when nothing was carried");
        })
    });
    assert_eq!(crate::workspace::card::session_drop::drop_word(None), "Resume here");
    assert_eq!(crate::workspace::card::session_drop::drop_word(Some(crate::chat_states::NOT_RESUMED_BUSY)), "In use");
}
