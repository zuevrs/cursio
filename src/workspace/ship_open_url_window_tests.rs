//! A link that the system cannot open says so (b3397): a press on the address of a pull request, of a check or of a branch's page hands it to the system and says nothing when the system
//! took it; an address that the system cannot take (nothing after the scheme, a space in it, a scheme that is no web address) is not handed over and is said in the corner of the pane,
//! with the address in the words, so that a press is never answered with nothing. The windows are GPUI's test platform: it keeps the last address that it was given and opens nothing.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{Entity, TestAppContext};

fn note(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| view.read(cx).panes.get(&1).and_then(|pane| pane.note.as_ref().map(|note| (note.text.clone(), note.bad))))
}

fn press(cx: &mut TestAppContext, view: &Entity<Workspace>, address: &str) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.ship_open_url(address, cx)));
}

#[gpui_kit::test]
fn an_address_that_the_system_takes_is_opened_and_one_that_it_cannot_take_is_said_and_never_handed_over(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    });
    let good = "https://github.com/o/r/pull/12";
    press(cx, &view, good);
    assert_eq!(cx.opened_url().as_deref(), Some(good), "the address was handed to the system");
    assert_eq!(note(cx, &view), None, "and the pane says nothing: the page opening is the answer");
    for bad in ["https://", "http:///x", "https://exa mple.com/a", "javascript:alert(1)", "file:///etc/hosts"] {
        press(cx, &view, bad);
        let said = note(cx, &view);
        assert!(said.as_ref().is_some_and(|(words, trouble)| words.contains(bad) && *trouble), "{bad:?}: the pane says that it could not be opened, with the address: {said:?}");
        assert_eq!(cx.opened_url().as_deref(), Some(good), "{bad:?}: and it is never handed to the system");
    }
}
