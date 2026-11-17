//! The bar over the picture in a window of Windows. A Mac has the lights of its window at the left end of the bar, and the bar keeps clear of them; a window of Windows has its three
//! buttons at the right end, where the bar's own close button stands, and nothing at the left end: the bar gives the left end the margin that every bar has, and the right end the
//! room that the window's buttons take where they are drawn (`caption::room`).

use super::*;

/// Where the title of the bar begins and where its last button, the close, ends.
fn ends(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (f32, f32) {
    let found = boxes(cx, handle);
    let at = |name: &str| *found.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", found.keys().collect::<Vec<_>>()));
    let (title, close) = (at("viewer-title"), at("viewer-close"));
    (title.0, close.0 + close.2)
}

#[gpui_kit::test]
fn the_bar_keeps_clear_of_the_lights_on_a_mac_and_on_windows_of_the_three_buttons_at_the_right_end(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("bar.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    let (left, right) = ends(cx, handle);
    assert!((left - 84.0).abs() < 0.5 && (right - (800.0 - crate::design::SM)).abs() < 0.5, "a Mac: the lights at the left end, nothing at the right: {left} {right}");
    let _windows = crate::caption::pretend_windows();
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
    let room = cx.update_window(handle, |_, window, _| crate::caption::room(window)).expect("the window is open");
    assert!(room > 100.0, "the three buttons take room at the right end of a window of Windows: {room}");
    let (left, right) = ends(cx, handle);
    assert!((left - crate::design::MD).abs() < 0.5, "Windows: no lights, so the title begins at the margin: {left}");
    assert!((right - (800.0 - crate::design::SM - room)).abs() < 0.5, "and the close button stops where the room of the three buttons begins: {right}");
}
