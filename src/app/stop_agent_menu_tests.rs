//! The Edit menu's `Stop the Agent`: one line, right after `Ask Agent`, that carries the action `StopAgent` (`workspace/stop_door.rs` hears it only while the Thread in front has something to stop,
//! so the system draws the line dim the rest of the time; that is read in `workspace/stop_door_window_tests.rs`). It has no key of its own. The line is found by its action and not by its words.

use super::*;
use gpui_kit::{Action, OwnedMenuItem, TestAppContext};

#[gpui_kit::test]
fn the_edit_menu_has_one_line_that_stops_the_agent_right_after_ask_agent(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        set_menus(cx);
    });
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let edit = menus.into_iter().find(|menu| menu.name.as_ref() == "Edit").expect("the Edit menu");
    let actions: Vec<Box<dyn Action>> = edit
        .items
        .into_iter()
        .filter_map(|item| match item {
            OwnedMenuItem::Action { action, .. } => Some(action),
            _ => None,
        })
        .collect();
    assert_eq!(actions.iter().filter(|action| action.partial_eq(&StopAgent)).count(), 1, "one line for it");
    let at = actions.iter().position(|action| action.partial_eq(&StopAgent)).expect("the line");
    assert!(at > 0 && actions[at - 1].partial_eq(&AskAgent), "it stands right after the line that asks the agent");
    // No other menu has it too.
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let elsewhere = menus
        .iter()
        .filter(|menu| menu.name.as_ref() != "Edit")
        .flat_map(|menu| menu.items.iter())
        .filter(|item| matches!(item, OwnedMenuItem::Action { action, .. } if action.partial_eq(&StopAgent)))
        .count();
    assert_eq!(elsewhere, 0, "the Edit menu is its one place");
}

#[test]
fn it_has_no_key_in_the_table() {
    assert!(
        !crate::keymap::table::ROWS.iter().any(|row| (row.make)().partial_eq(&StopAgent)),
        "no row of the table of keys runs it: Escape is the field's, and a person who wants a key gives the command one"
    );
}
