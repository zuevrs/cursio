//! The address bar of the pane when another page comes to the front (`native_in_front_changed`), in a window of the test platform whose pages are a host that keeps what it was asked
//! (`life_kit_tests.rs`): a blank page has an empty bar with the keyboard in it, whatever was typed in the bar for the page before, and a page that has an address has the keyboard itself.
//! Nothing starts a web view.
use super::life_kit_tests::*;
use super::scene_tests::{rows_now, the_field_has_the_keyboard, type_in_the_field};
use super::*;
use crate::workspace::float_window_tests::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The words that stand in the address bar.
fn the_bar(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    cx.update(|cx| ws.read(cx).browser.field.as_ref().map(|field| field.read(cx).text().to_string()).unwrap_or_default())
}

/// Whether the page has the keyboard.
fn the_page_has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> bool {
    handle.update(cx, |_, window, cx| ws.read(cx).browser_has_keyboard(window)).expect("the window is open")
}

/// The keyboard goes to the bar, as the key for the address does it, and words are typed over what it chose.
fn type_for_the_page(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, text: &str) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.browser_edit_address(window, cx))).expect("the window is open");
    type_in_the_field(cx, handle, ws, text);
}

#[gpui_kit::test]
fn a_new_blank_tab_has_an_empty_bar_with_the_keyboard_in_it_whatever_was_typed_for_the_page_before(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    type_for_the_page(cx, handle, &ws, "half an add");
    assert_eq!(the_bar(cx, &ws), "half an add", "the words are in the bar");
    assert!(rows_now(cx, &ws).is_some(), "and the bar offers rows for them");
    open_tab(cx, handle, &ws, None);
    settle(cx, handle);
    assert_eq!(the_bar(cx, &ws), "", "a page that is at no address has no words in its bar: what was typed was for the page before");
    assert!(the_field_has_the_keyboard(cx, handle, &ws), "and the bar has the keyboard, for the address that will be typed");
    assert_eq!(rows_now(cx, &ws), None, "no rows are offered for words that are gone");
    agree(cx, &ws, &host, "after the new tab");
}

#[gpui_kit::test]
fn a_blank_tab_that_is_chosen_has_an_empty_bar_too(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    let first = front(cx, &ws);
    let blank = open_tab(cx, handle, &ws, None);
    select_tab(cx, handle, &ws, first);
    settle(cx, handle);
    assert!(the_page_has_the_keyboard(cx, handle, &ws), "the page that has an address has the keyboard");
    type_for_the_page(cx, handle, &ws, "typed for the first page");
    assert!(rows_now(cx, &ws).is_some());
    select_tab(cx, handle, &ws, blank);
    settle(cx, handle);
    assert_eq!(front(cx, &ws), blank);
    assert_eq!(the_bar(cx, &ws), "", "the blank page has nothing in its bar, and not what was typed for the first");
    assert!(the_field_has_the_keyboard(cx, handle, &ws));
    assert_eq!(rows_now(cx, &ws), None);
    agree(cx, &ws, &host, "after the blank tab was chosen");
}

#[gpui_kit::test]
fn a_blank_tab_that_comes_when_the_page_has_the_keyboard_takes_it_into_an_empty_bar(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let focus = ws.browser.focus.clone();
                window.focus(&focus, cx);
            })
        })
        .expect("the window is open");
    assert!(the_page_has_the_keyboard(cx, handle, &ws));
    open_tab(cx, handle, &ws, None);
    settle(cx, handle);
    assert_eq!(the_bar(cx, &ws), "");
    assert!(the_field_has_the_keyboard(cx, handle, &ws), "the keyboard is in the bar of the new tab");
    assert!(!the_page_has_the_keyboard(cx, handle, &ws));
    agree(cx, &ws, &host, "after the new tab");
}

#[gpui_kit::test]
fn a_page_that_has_an_address_takes_the_keyboard_from_the_bar_when_it_comes_to_the_front(cx: &mut TestAppContext) {
    let (_guard, handle, ws, host) = open(cx);
    type_for_the_page(cx, handle, &ws, "half an add");
    open_tab(cx, handle, &ws, Some("https://two.test/"));
    settle(cx, handle);
    assert!(!the_field_has_the_keyboard(cx, handle, &ws), "the bar has not the keyboard");
    assert!(the_page_has_the_keyboard(cx, handle, &ws), "the page has it");
    assert_eq!(rows_now(cx, &ws), None, "and no rows stand under a bar that is not typed in");
    agree(cx, &ws, &host, "after the page was opened");
}
