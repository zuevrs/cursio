//! `Clear browsing data` takes away the logins, the cookies and the pages seen, which cannot be given back: the first press asks, and only the second clears.
use super::scene_tests::{with_pages_seen, SEEN};
use super::*;
use gpui_kit::TestAppContext;

#[test]
fn the_first_press_asks_and_the_second_does() {
    let mut asked = false;
    assert!(!clear_press(&mut asked), "the first press does nothing but ask");
    assert!(asked);
    assert!(clear_press(&mut asked), "the press after it does the act");
    assert!(!asked, "and what was asked is done with");
    assert!(!clear_press(&mut asked), "a third press asks again");
}

#[gpui_kit::test]
fn a_press_on_the_button_asks_first_and_opening_the_settings_again_asks_afresh(cx: &mut TestAppContext) {
    let (_guard, _handle, ws, _went) = with_pages_seen(cx, &SEEN);
    let seen = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).browser.native.as_ref().map(|native| native.visited.list("", 10).len()));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_open_sheet(Sheet::Settings, cx)));
    assert_eq!(cx.update(|cx| ws.read(cx).browser.native.as_ref().map(|native| native.clear_asked)), Some(false), "the settings open with nothing asked");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_clear_pressed(cx)));
    assert_eq!(cx.update(|cx| ws.read(cx).browser.native.as_ref().map(|native| native.clear_asked)), Some(true), "the first press asks");
    assert_eq!(seen(cx), Some(SEEN.len()), "and the pages seen are still there");
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_open_sheet(Sheet::History, cx)));
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_open_sheet(Sheet::Settings, cx)));
    assert_eq!(cx.update(|cx| ws.read(cx).browser.native.as_ref().map(|native| native.clear_asked)), Some(false), "a sheet that is opened again asks afresh");
}
