//! A float stands over the person's own pages. Once the window has them the system's views sit above everything that the panes' layer paints and under the window's own layer (the
//! deferred one: the list, the cards, the menus, the sheets), so a float, which was one of the panes' layer, was out of sight and out of reach wherever a page lay under it. The tests
//! read the ORDER that the window paints in (`probe::painted_over`: the sentinel is the last thing of the panes' layer) and a press, never a point. The window is GPUI's test platform,
//! the pages are a stand-in host that does nothing (`Quiet`).

use super::head_like_thread_tests::Quiet;
use super::*;
use crate::probe;
use crate::workspace::float_minimize_tests::names;
use crate::workspace::float_window_tests::{run, with_a_float};
use crate::workspace::popover_kit::click;
use crate::workspace::tab_menu_card_tests::render_frame;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_float_is_laid_with_the_layer_that_is_over_the_pages_once_the_window_has_them_and_with_the_panes_before(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    // No pages of the system's own: nothing lies over them, and the float is one of the panes' layer as it was.
    probe::start_counting_places();
    render_frame(handle, cx);
    assert!(probe::drawn_of("float-head-2").is_some(), "the float is drawn");
    assert_eq!(probe::painted_over("float-head-2", "native-sentinel"), None, "a window without pages has no sentinel for the float to lie over");
    // The window has the pages now, as it has for the rest of its life once a Browser tab was opened in it.
    run(cx, handle, &view, |ws, window, cx| ws.native_stand_in(Rc::new(Quiet), window, cx));
    probe::start_counting_places();
    render_frame(handle, cx);
    assert!(probe::drawn_of("float-head-2").is_some(), "the float is still drawn");
    assert_eq!(
        probe::painted_over("float-head-2", "native-sentinel"),
        Some(true),
        "the float is painted after the last thing of the panes' layer, with the window's own layer, so that the system's view lies under it and not over it"
    );
}

#[gpui_kit::test]
fn a_float_over_the_pages_takes_the_presses_that_are_meant_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    run(cx, handle, &view, |ws, window, cx| ws.native_stand_in(Rc::new(Quiet), window, cx));
    assert!(names(cx, handle).contains(&"float-2".to_string()), "the float is drawn: {:?}", names(cx, handle));
    click(cx, handle, "float-", "float-minimize-2");
    let seen = names(cx, handle);
    assert!(seen.contains(&"float-chip-2".to_string()) && !seen.contains(&"float-2".to_string()), "its minus put it away, so the press came to it: {seen:?}");
}
