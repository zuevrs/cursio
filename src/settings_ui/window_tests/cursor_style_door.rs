//! The palette command that takes Settings to a row of the cursor: `Change cursor blink interval` opens the Terminal page and lights the row that the blink is on
//! (`SettingsView::show_row`). The shape of the cursor was the other door of this file until `Change cursor style` became a list of the five shapes (b5133): that command writes
//! the setting itself and no longer takes Settings to its row.

use super::*;

#[gpui_kit::test]
fn the_blink_door_takes_the_page_to_the_blink_row_and_lights_it(cx: &mut TestAppContext) {
    let config = Config::parse("").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::General, &config);
    assert!(!said(cx, &view).contains("lit:"), "no row is lit before a door is used: {}", said(cx, &view));

    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_cursor_blink_interval(window, cx))).expect("the window is open");
    let told = said(cx, &view);
    assert!(told.contains("  lit: Blink interval on terminal\n"), "the door of the blink lights the row of the blink on the Terminal page: {told}");
}
