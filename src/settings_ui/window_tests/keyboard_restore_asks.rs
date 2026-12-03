//! The Keyboard page, `Restore all defaults`: it puts every command's keys back and takes the prefix away, so it asks first, as the Reset of the Browser does. The first press picks nothing and the page
//! says that it asked (a line of the dump, for scripts); the press after it does the work. Anything else that is done on the page (another change, a recording, leaving the page) drops the question, so
//! that a press that comes after it is a first press again and nobody puts their keys back by a press that answered a question from a while ago.

use super::keyboard_page::{given, open, touch};
use super::*;

const ASKED: &str = "keys: restore asked once\n";

#[gpui_kit::test]
fn the_first_press_asks_and_the_press_after_it_puts_the_keys_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &given("[keys]\nnew-tab = [\"cmd-shift-x\"]\n"));
    let (picked, _listening) = listen(cx, &view);
    assert!(!said(cx, &view).contains(ASKED), "nothing is asked at rest: {}", said(cx, &view));
    touch(cx, handle, &view, "key-restore-all");
    assert!(picked.borrow().is_empty(), "the first press only asks: {:?}", picked.borrow());
    assert!(said(cx, &view).contains(ASKED), "{}", said(cx, &view));
    touch(cx, handle, &view, "key-restore-all");
    assert_eq!(*picked.borrow(), [Pick::KeysRestore]);
    assert!(!said(cx, &view).contains(ASKED), "the question is answered: {}", said(cx, &view));
    // The press after the answer asks again: the answer was for that question only.
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "key-restore-all");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    assert!(said(cx, &view).contains(ASKED), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn another_change_a_recording_or_leaving_the_page_drops_the_question(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &given("[keys]\nnew-tab = [\"cmd-shift-x\"]\nquit = []\n"));
    let (picked, _listening) = listen(cx, &view);
    // Another change of the page: the Reset of one command.
    touch(cx, handle, &view, "key-restore-all");
    assert!(said(cx, &view).contains(ASKED), "{}", said(cx, &view));
    touch(cx, handle, &view, "key-reset-new-tab");
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("new-tab", None)])]);
    assert!(!said(cx, &view).contains(ASKED), "{}", said(cx, &view));
    // A recording begins.
    touch(cx, handle, &view, "key-restore-all");
    assert!(said(cx, &view).contains(ASKED), "{}", said(cx, &view));
    touch(cx, handle, &view, "key-chord-new-tab-0");
    assert!(said(cx, &view).contains("keys: recording new-tab"), "{}", said(cx, &view));
    assert!(!said(cx, &view).contains(ASKED), "{}", said(cx, &view));
    // The page is left and come back to.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Terminal, window, cx))).expect("the window is open");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Shortcuts, window, cx))).expect("the window is open");
    drawn(cx, handle);
    picked.borrow_mut().clear();
    touch(cx, handle, &view, "key-restore-all");
    assert!(said(cx, &view).contains(ASKED), "{}", said(cx, &view));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Terminal, window, cx))).expect("the window is open");
    assert!(!said(cx, &view).contains(ASKED), "leaving the page: {}", said(cx, &view));
    assert!(picked.borrow().is_empty(), "no press of Restore did anything but ask: {:?}", picked.borrow());
}
