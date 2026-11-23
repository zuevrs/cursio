//! What the Keyboard page says of a key that the system keeps (b3550; `keymap/reserved.rs`): a key recorded for a command that macOS takes before the window is asked
//! is told under the row, once, with the name of what holds it, and is given all the same; a key that the system does not keep is told nothing of.

use super::keyboard_page::{hit, open, plus};
use super::*;

#[gpui_kit::test]
fn a_key_that_the_system_keeps_is_told_once_under_its_row_with_who_has_it_and_is_still_given(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    plus(cx, handle, &view, "find");
    hit(cx, handle, "ctrl-cmd-q");
    let said_now = said(cx, &view);
    assert!(said_now.contains("keys: note under find: ") && said_now.contains("locking the screen"), "{said_now}");
    assert_eq!(picked.borrow().len(), 1, "the page says what it knows and the person decides: the key is given");
    // The same key for another command: the person knows by now.
    plus(cx, handle, &view, "find-next");
    hit(cx, handle, "ctrl-cmd-q");
    assert!(!said(cx, &view).contains("note under find-next"), "the second time it is not said again: {}", said(cx, &view));
}

#[gpui_kit::test]
fn a_key_that_nothing_keeps_is_told_nothing_of(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    plus(cx, handle, &view, "find");
    hit(cx, handle, "alt-cmd-y");
    assert!(!said(cx, &view).contains("note under find"), "{}", said(cx, &view));
}
