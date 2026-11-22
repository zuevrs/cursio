//! The two palette commands that change one setting of the cursor: each opens Settings on the Terminal page and lights the row that its setting is on (`SettingsView::show_row`),
//! the shape for `Change cursor style` and the time between the blinks for `Change cursor blink interval`.

use super::*;

#[gpui_kit::test]
fn change_cursor_style_takes_the_page_to_the_shape_row_and_lights_it_and_the_blink_door_still_lights_its_own(cx: &mut TestAppContext) {
    let config = Config::parse("").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::General, &config);
    assert!(!said(cx, &view).contains("lit:"), "no row is lit before a door is used: {}", said(cx, &view));

    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_cursor_style(window, cx))).expect("the window is open");
    let told = said(cx, &view);
    assert!(told.contains("  lit: Shape on terminal\n"), "the door of the style lights the row Shape of the Terminal page: {told}");

    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_cursor_blink_interval(window, cx))).expect("the window is open");
    let told = said(cx, &view);
    assert!(told.contains("  lit: Blink interval on terminal\n") && !told.contains("lit: Shape"), "the door of the blink lights the row of the blink and the shape's light is gone: {told}");
}
