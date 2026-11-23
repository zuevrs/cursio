//! `hide_private` in a window: the name of a tab says a mask for an email address while the setting is on (`apply_config` moves it with the window open, no restart), the tab is still called what it was
//! (a rename starts from the name, and a record of a closed tab keeps it), and the name is back as it was when the setting is turned off. A window of GPUI's test platform with a stand-in pane.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::TestAppContext;

// A number that no other test gives a pane.
const PANE: PaneId = 9641;
const ADDRESS: &str = "roman@example.com";

fn follow(cx: &mut TestAppContext, workspace: &Entity<Workspace>, hide_private: bool) {
    let config = Config { hide_private, ..Config::default() };
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&config, cx)));
}

/// What the tab says and what the tab is called.
fn said(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (String, String) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.tab_label(0, cx).0, ws.tab_label_plain(0, cx).0)
    })
}

#[gpui_kit::test]
fn the_name_of_a_tab_says_a_mask_for_an_address_while_the_setting_is_on_and_the_tab_is_called_what_it_was(cx: &mut TestAppContext) {
    let name = format!("mail {ADDRESS} today");
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], &name, window, cx);
        ws
    });
    let (shown, plain) = said(cx, &workspace);
    assert_eq!((shown.as_str(), plain.as_str()), (name.as_str(), name.as_str()), "nothing is hidden until the setting is on");
    follow(cx, &workspace, true);
    let (shown, plain) = said(cx, &workspace);
    assert!(!shown.contains(ADDRESS) && shown.contains(crate::privacy::EMAIL_MASK), "the address is a mask in what is drawn: {shown}");
    assert!(shown.starts_with("mail ") && shown.ends_with(" today"), "and the words around it stay: {shown}");
    assert_eq!(plain, name, "the tab is called what it was");
    follow(cx, &workspace, false);
    assert_eq!(said(cx, &workspace), (name.clone(), name), "the name is back as it was when the setting is turned off");
}

#[gpui_kit::test]
fn a_name_with_no_address_in_it_is_the_same_with_the_setting_on(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "work on the api", window, cx);
        ws
    });
    follow(cx, &workspace, true);
    assert_eq!(said(cx, &workspace), ("work on the api".to_string(), "work on the api".to_string()));
}
