//! The tip of the agent's name in the head of a pane (`Switch agent…`; and in the row over the field of an empty Thread that works in no folder, `newroom::agent_door`; `build80_thread_first_seams`,
//! u3): it says what the name opens, so it is not drawn over the list of agents that the name itself opened (`menu_open` in `pane_view`; the test is held on the head's name since
//! build305, whose Thread has the foot line's chain and no row over the field). GPUI builds a tip half a second after the pointer came onto a control and does not take back
//! one that is on its way when the control is pressed, so the press that opens the list is followed by the tip unless the element has no tip any more
//! in the frame that the press made.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::agent_switch_tests::own_catalogue;
use super::popover_kit::{click_at, spots};
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, MouseMoveEvent, TestAppContext, point, px};
use std::time::Duration;

const THREAD: PaneId = 81;

/// The pointer moves to this point of the window, and a frame is drawn.
fn hover(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(MouseMoveEvent { position: point(px(x), px(y)), pressed_button: None, modifiers: Modifiers::default() }),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
}

/// The pointer rests where it is: the clock of the tip runs past its delay, and a frame is drawn.
fn rest(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.executor().advance_clock(Duration::from_millis(600));
    crate::widgets::advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
}

#[gpui_kit::test]
fn the_tip_of_the_agent_in_the_row_does_not_come_over_the_list_that_a_press_on_it_opened(cx: &mut TestAppContext) {
    let home = TestHome::new("door-tip");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| ws.update(cx, |ws, _| own_catalogue(ws)));
    begins_a_thread(&ws, THREAD, "Alpha", &home, cx);
    // The row over the field of an empty Thread stood in a pane under 420 points, and the test was held there. Mended with build305 (the owner's A910, way C: the row over the field is gone at
    // every width where the foot line has the chain, and it has it from 0 points, as the foot line has the folder and where the Thread runs): this Thread works in a folder, so the door whose
    // tip is held is the name of the agent in the head of the pane, which opens the same list with the same tip (`Switch agent…`), in the same narrow window.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(400.0), px(836.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    let name = format!("pane-head-name-{THREAD}");
    let door = spots(cx, handle, &name).get(&name).copied().expect("the head of the pane names the agent of the Thread");
    let middle = (door[0] + door[2] / 2.0, door[1] + door[3] / 2.0);

    // At rest the pointer on the name brings the tip that says what the name opens, and a pointer that leaves it takes the tip away.
    hover(cx, handle, middle);
    rest(cx, handle);
    assert!(probe::drawn_of("tooltip").is_some(), "the tip of the agent's name is drawn when the pointer rests on it and nothing is open");
    hover(cx, handle, (4.0, 4.0));
    rest(cx, handle);
    assert!(probe::drawn_of("tooltip").is_none(), "and it goes when the pointer does");

    // The press comes while the tip is on its way, and the list that it opens is under the pointer, which rests where it is.
    hover(cx, handle, middle);
    click_at(cx, handle, middle.0, middle.1);
    assert!(cx.update(|cx| ws.read(cx).pane_menu.is_some()), "the press opened the list of agents");
    rest(cx, handle);
    assert!(probe::drawn_of("tooltip").is_none(), "no tip comes over the list that the name opened");

    // The list is put away and the pointer comes back: the tip is the name's again.
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.close_pane_menu(window, cx))).unwrap();
    cx.run_until_parked();
    hover(cx, handle, (4.0, 4.0));
    rest(cx, handle);
    hover(cx, handle, (middle.0 - 3.0, middle.1));
    rest(cx, handle);
    assert!(probe::drawn_of("tooltip").is_some(), "and it is back when no menu of the pane is open");
}
