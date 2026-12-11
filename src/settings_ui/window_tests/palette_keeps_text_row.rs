//! The switch `Keep palette text` on the Keyboard page (b3632): one row with a switch that is off until the file says `palette_keeps_text = true`, and a press that
//! picks the other end. What the palette does with the words is walked in `workspace/palette_keeps_text_window_tests.rs`; that the search finds the row is the lock-step test of
//! `searchable_of`.

use super::keyboard_page::{given, open, touch};
use super::*;

#[gpui_kit::test]
fn the_row_is_named_for_the_scripts_once_and_its_switch_is_off_until_the_file_says_it_is_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The row stands behind `More`.
    let boxes = drawn_to(cx, handle, &view, "settings-row-keep-palette-text");
    assert!(
        boxes.has("settings-row-keep-palette-text"),
        "the row is named for its title: {:?}",
        boxes.0.keys().filter(|name| name.contains("palette")).collect::<Vec<_>>()
    );
    // The file says nothing: the palette opens empty, so a press asks it to keep the last text.
    touch(cx, handle, &view, "settings-palette-keeps-text");
    assert_eq!(*picked.borrow(), [Pick::PaletteKeepsText(true)]);
    // The file says it keeps the text: a press asks it not to.
    let on = given("palette_keeps_text = true\n");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    touch(cx, handle, &view, "settings-palette-keeps-text");
    assert_eq!(*picked.borrow(), [Pick::PaletteKeepsText(true), Pick::PaletteKeepsText(false)]);
    // The file says it does not keep it in as many words: the same as saying nothing.
    let off = given("palette_keeps_text = false\n");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    touch(cx, handle, &view, "settings-palette-keeps-text");
    assert_eq!(picked.borrow().last(), Some(&Pick::PaletteKeepsText(true)));
}
