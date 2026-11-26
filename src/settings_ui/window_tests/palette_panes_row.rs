//! The switch `Show panes in the palette` on the Keyboard page: one row with a switch that is off until the file says `palette_panes = true`, and a press that picks the other end. What the
//! palette lists when it is on is walked in `workspace/palette_panes_window_tests.rs`; that the search finds the row is the lock-step test of `searchable_of`.

use super::super::keyboard_page::narrowed;
use crate::keymap::table::row_of;
use super::keyboard_page::{given, open, touch};
use super::*;

#[gpui_kit::test]
fn the_switch_is_off_until_the_file_says_it_is_on_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    touch(cx, handle, &view, "settings-palette-panes");
    assert_eq!(*picked.borrow(), [Pick::PalettePanes(true)], "the file says nothing: the palette lists tabs only, so a press asks it to list panes");
    let on = given("palette_panes = true\n");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    touch(cx, handle, &view, "settings-palette-panes");
    assert_eq!(*picked.borrow(), [Pick::PalettePanes(true), Pick::PalettePanes(false)], "the file says it lists them: a press asks it not to");
    let off = given("palette_panes = false\n");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    touch(cx, handle, &view, "settings-palette-panes");
    assert_eq!(picked.borrow().last(), Some(&Pick::PalettePanes(true)), "off in as many words is the same as saying nothing");
}

#[test]
fn the_filter_of_the_page_keeps_the_row_for_the_words_of_what_it_does_and_not_for_a_key() {
    let keys = Config::default().keys;
    let own_rows = |typed: &str| -> Vec<&'static str> { narrowed(typed, &keys).expect("something was typed").into_iter().filter(|id| row_of(id).is_none()).collect() };
    assert_eq!(own_rows("palette panes"), ["panes"], "the words of the row keep it and not the row of the palette's text beside it");
    assert_eq!(own_rows("go to anything"), ["panes"]);
    assert!(own_rows("cmd+k").is_empty(), "a key lists commands, and no row of the page's own that has it");
}
