//! The rows under the address field of the person's pages (`native_pane/suggest.rs`), in a window of the test platform with a stand-in for the system's web view: typing makes them, the keys
//! move among them, Enter and a press open one, and they are gone when the keyboard leaves the field. The words and the order of the rows are `browser::native::suggest`'s own tests;
//! this is what the window does with them.
use super::scene_tests::{SEEN, press, rows_now, the_field_has_the_keyboard, type_in_the_field, with_pages_seen};
use crate::browser::native::suggest::Row;
use crate::workspace::float_window_tests::settle;
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn typing_in_the_address_field_offers_what_enter_does_and_the_pages_seen_that_hold_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &SEEN);
    assert_eq!(rows_now(cx, &ws), None, "nothing is offered before a word is typed");
    type_in_the_field(cx, handle, &ws, "rust");
    let (rows, lit) = rows_now(cx, &ws).expect("rows stand under the field");
    assert_eq!(lit, 0, "the light is on what Enter does by itself");
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(matches!(&rows[0], Row::Search(words) if words == "rust"), "{rows:?}");
    assert_eq!(rows[1].url(), Some("https://rust-lang.org/learn"), "the page whose address starts with the words comes first: {rows:?}");
    assert_eq!(rows[2].url(), Some("https://news.example/rust-release"), "{rows:?}");
    let spots = kit::spots(cx, handle, "native-suggest-row-");
    assert_eq!(spots.len(), 3, "each row is drawn: {spots:?}");
    let (first, last) = (spots["native-suggest-row-0"], spots["native-suggest-row-2"]);
    assert!(last[1] > first[1], "the rows stand one under the other: {spots:?}");
    assert!(first[1] > 0.0 && first[1] < 400.0, "the card hangs from the top of the pane, under the head: {spots:?}");
}

#[gpui_kit::test]
fn the_arrows_move_the_light_and_enter_opens_the_page_it_is_on(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_pages_seen(cx, &SEEN);
    type_in_the_field(cx, handle, &ws, "rust");
    press(cx, handle, "down");
    press(cx, handle, "down");
    assert_eq!(rows_now(cx, &ws).map(|(_, lit)| lit), Some(2));
    // MENDED to the new fact: the light stopped at the last row; the arrows of every list come round (`controls::walk`), so a tap on Down goes on to the first row and Up from it to the last.
    press(cx, handle, "down");
    assert_eq!(rows_now(cx, &ws).map(|(_, lit)| lit), Some(0), "from the last row Down comes round to the first");
    press(cx, handle, "up");
    assert_eq!(rows_now(cx, &ws).map(|(_, lit)| lit), Some(2), "and from the first Up goes to the last");
    press(cx, handle, "up");
    assert_eq!(rows_now(cx, &ws).map(|(_, lit)| lit), Some(1));
    press(cx, handle, "enter");
    assert_eq!(went.to.borrow().as_slice(), ["https://rust-lang.org/learn"], "Enter opened the page that was lit");
    assert_eq!(rows_now(cx, &ws), None, "and the rows are gone");
    assert!(!the_field_has_the_keyboard(cx, handle, &ws), "the keyboard went to the page");
}

#[gpui_kit::test]
fn an_arrow_that_is_held_stops_at_the_last_row_and_one_that_is_tapped_comes_round(cx: &mut TestAppContext) {
    // The table of the keys that are down is the app's own, put on before the window's listener as the app does at its start.
    cx.update(|cx| crate::key_repeat::install(cx));
    let (_guard, handle, ws, _) = with_pages_seen(cx, &SEEN);
    type_in_the_field(cx, handle, &ws, "rust");
    press(cx, handle, "down");
    press(cx, handle, "down");
    assert_eq!(rows_now(cx, &ws).map(|(_, lit)| lit), Some(2));
    // The system says that the key is held: it repeats keys, and the next press of Down is its repeat, which goes on to the end and no further.
    let held = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("down").expect("a key"), is_held: true, prefer_character_input: false };
    handle.update(cx, |_, window, cx| crate::key_repeat::heard(&held, window, cx)).expect("the window is open");
    press(cx, handle, "down");
    assert_eq!(rows_now(cx, &ws).map(|(_, lit)| lit), Some(2), "a key that is held stops at the last row, and is not cycled by a finger that stays on it");
    handle.update(cx, |_, window, _| crate::key_repeat::released(window, &held.keystroke)).expect("the window is open");
    press(cx, handle, "down");
    assert_eq!(rows_now(cx, &ws).map(|(_, lit)| lit), Some(0), "a press after the key was let go of is a tap, and comes round");
}

#[gpui_kit::test]
fn enter_on_the_first_row_is_the_fields_own_and_opens_the_line_as_it_stands(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_pages_seen(cx, &SEEN);
    type_in_the_field(cx, handle, &ws, "rust");
    press(cx, handle, "enter");
    let opened = went.to.borrow().clone();
    assert_eq!(opened.len(), 1, "{opened:?}");
    assert!(opened[0].contains("rust") && opened[0].starts_with("https://"), "the words were searched for, as Enter in the field does: {opened:?}");
    assert_eq!(rows_now(cx, &ws), None);
}

#[gpui_kit::test]
fn escape_puts_the_rows_away_and_the_next_escape_is_the_fields(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &SEEN);
    type_in_the_field(cx, handle, &ws, "rust");
    press(cx, handle, "escape");
    assert_eq!(rows_now(cx, &ws), None, "the first Escape puts the rows away");
    assert!(the_field_has_the_keyboard(cx, handle, &ws), "and leaves the keyboard in the field");
    press(cx, handle, "escape");
    assert!(!the_field_has_the_keyboard(cx, handle, &ws), "the next one gives the keyboard back to the page");
}

#[gpui_kit::test]
fn the_rows_go_when_the_keyboard_leaves_the_field_and_when_the_words_do(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &SEEN);
    type_in_the_field(cx, handle, &ws, "rust");
    assert!(rows_now(cx, &ws).is_some());
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let focus = ws.browser.focus.clone();
                window.focus(&focus, cx);
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    assert_eq!(rows_now(cx, &ws), None, "a press on the page took the keyboard from the field: no rows");
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_edit_address(window, cx))).expect("the window is open");
    type_in_the_field(cx, handle, &ws, "rust");
    assert!(rows_now(cx, &ws).is_some());
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let field = ws.browser.field.clone().expect("the address field is open");
                field.update(cx, |field, cx| field.clear(window, cx));
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    assert_eq!(rows_now(cx, &ws), None, "an emptied field offers nothing");
}

#[gpui_kit::test]
fn a_press_on_a_row_opens_it(cx: &mut TestAppContext) {
    let (_guard, handle, ws, went) = with_pages_seen(cx, &SEEN);
    type_in_the_field(cx, handle, &ws, "rust");
    kit::click(cx, handle, "native-suggest-row-", "native-suggest-row-2");
    assert_eq!(went.to.borrow().as_slice(), ["https://news.example/rust-release"]);
    assert_eq!(rows_now(cx, &ws), None);
}

#[gpui_kit::test]
fn a_line_that_can_be_opened_nowhere_offers_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &SEEN);
    type_in_the_field(cx, handle, &ws, "javascript:alert(1)");
    assert_eq!(rows_now(cx, &ws), None, "a page made of script is not offered, and no page of the history holds the line");
}
