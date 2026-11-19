//! The list of tabs that holds still under the pointer (`b2855`, his A1011b): with the eye on and `Needs you` first (`eye_group`), a row whose agent begins to ask goes to the top of the list,
//! and it went there while the pointer was on its way to the row that had been there. The order that the rows have when the pointer comes onto the list is the order they keep for as long as it
//! stays on it (`hold_still`): a row that changes state shows the new state where it stands, the keys count the rows as they are drawn, and the list takes the order it should have in the
//! first frame after the pointer left. A window of GPUI's test platform with the five tabs of `eye_group_tests`.

use super::eye_group_tests::{drawn_order, key_order, open, say_now};
use super::*;
use crate::config::EyeGroup;
use crate::wire::AgentState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, MouseMoveEvent, PlatformInput, TestAppContext};

/// The pointer is at (`x`, `y`) of the window with no button down, and two frames are drawn: the first tells the window of the news, the second is the one that has it.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        let _ = window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::none() }), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer rests on the row of the tab at `place`, as the last frame drew it.
fn rest_on(cx: &mut TestAppContext, handle: AnyWindowHandle, place: usize) {
    let at = crate::probe::centre(&format!("side-tab-{place}")).expect("the row is drawn");
    point_at(cx, handle, at);
}

/// Where the pointer is when it is over the panes and not over the list: the window is 1000 by 700 points and the list is at the left.
const OVER_THE_PANES: (f32, f32) = (900.0, 600.0);

/// The rows as `describe_sidebar` says them: the line of each, from the top.
fn rows_said(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    let said = cx.update(|cx| workspace.read(cx).describe_sidebar(cx));
    said.lines().filter(|line| line.trim_start().starts_with("row ")).map(|line| line.trim().to_string()).collect()
}

#[gpui_kit::test]
fn the_rows_keep_their_places_while_the_pointer_is_on_the_list_and_settle_in_the_first_frame_after_it_left(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, EyeGroup::NeedsYou, true);
    assert_eq!(drawn_order(cx, handle), [2, 4, 1, 0, 3], "the list as the agents say it: what asks, what failed, what finished unseen, what works");

    // The pointer comes onto the row at the foot of the list: nothing moves because it came.
    rest_on(cx, handle, 3);
    assert_eq!(drawn_order(cx, handle), [2, 4, 1, 0, 3], "coming onto the list moves nothing");

    // The agent of that row begins to ask. Live it would be the second row (after the one that asked before it); under the pointer it stays where it is, and says what it says.
    say_now(cx, &workspace, 3, AgentState::Waiting);
    assert_eq!(drawn_order(cx, handle), [2, 4, 1, 0, 3], "the row that began to ask stays under the pointer");
    let said = rows_said(cx, &workspace);
    let row = said.iter().position(|line| line.starts_with("row 3 tab")).expect("the row is listed");
    assert_eq!(row, 4, "it is the last row of the list that is drawn: {said:#?}");
    assert!(said[row].contains(crate::rail::Look::Waiting.word()), "and its row says what it says now: {}", said[row]);
    assert_eq!(key_order(cx, handle, &workspace), [2, 4, 1, 0, 3], "the keys count the rows as they are drawn");

    // Another change while the pointer rests moves nothing either.
    say_now(cx, &workspace, 0, AgentState::Waiting);
    assert_eq!(drawn_order(cx, handle), [2, 4, 1, 0, 3], "no change of state moves a row while the pointer is on the list");

    // The pointer leaves for the panes: the first frame after it puts the rows in the order that they have now (0, 2 and 3 ask, in the order of the tabs; then 4 failed and 1 finished).
    point_at(cx, handle, OVER_THE_PANES);
    assert_eq!(drawn_order(cx, handle), [0, 2, 3, 4, 1], "the list settles when the pointer leaves");
    assert_eq!(key_order(cx, handle, &workspace), [0, 2, 3, 4, 1], "and the keys follow it");

    // The list that the pointer is not on follows the agents as it always did.
    say_now(cx, &workspace, 2, AgentState::Working);
    assert_eq!(drawn_order(cx, handle), [0, 3, 4, 1, 2], "off the list the order follows what the agents say");
}
