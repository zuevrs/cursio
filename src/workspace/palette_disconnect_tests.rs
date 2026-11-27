//! `Disconnect NAME` in the palette of the window (`computers_disconnected`, b4147): one line for each computer over ssh that is open, in the order Settings, Computers keeps them, none for This Mac and none for a
//! computer that is not open (its line is `Connect to NAME`, which is the way back for one that was disconnected), and a pick asks for the list of the disconnected with the name added. The window is GPUI's test
//! platform; the pane is a stand-in.
use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::config_edit::Pick;
use crate::machines::{Chip, Known, Status};
use crate::palette::Choice;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

/// This Mac, then `gamma` and `beta` open in that order, and `alpha`, which the file knows and which is not open because it was disconnected.
fn given(window: &mut Window, cx: &mut Context<Workspace>) -> Workspace {
    let mut ws = quiet_workspace(window, cx);
    ws.config.computers_disconnected = vec!["alpha".to_string()];
    let known = ["alpha", "beta", "gamma"].map(|name| Known { name: name.into(), host: format!("me@{name}").into() });
    ws.machines.update(cx, |machines, cx| {
        machines.set_known(known.to_vec(), cx);
        for name in ["gamma", "beta"] {
            machines.chips.push(Chip { name: name.into(), host: Some(format!("me@{name}").into()), status: Status::Ready, attention: 0 });
        }
        machines.active = 0;
    });
    ws
}

fn titles_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, wanted: impl Fn(&Choice) -> bool) -> Vec<String> {
    cx.update(|cx| workspace.read(cx).palette_entries(cx)).into_iter().filter(|entry| wanted(&entry.choice)).map(|entry| entry.title).collect()
}

#[gpui_kit::test]
fn each_computer_that_is_open_has_a_disconnect_line_and_one_that_was_disconnected_has_its_connect_line(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, given);
    assert_eq!(
        titles_of(cx, &workspace, |choice| matches!(choice, Choice::Disconnect(_))),
        ["Disconnect gamma", "Disconnect beta"],
        "the ones that are open, in the order of their chips; This Mac has none"
    );
    assert_eq!(titles_of(cx, &workspace, |choice| matches!(choice, Choice::Machine(name) if name == "alpha")), ["Connect to alpha"], "the way back is the line that it always had");
}

#[gpui_kit::test]
fn the_disconnect_lines_follow_the_order_that_settings_keeps(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = given(window, cx);
        ws.config.machine_order = vec!["beta".to_string(), "gamma".to_string()];
        ws
    });
    assert_eq!(titles_of(cx, &workspace, |choice| matches!(choice, Choice::Disconnect(_))), ["Disconnect beta", "Disconnect gamma"]);
}

#[gpui_kit::test]
fn a_pick_asks_for_the_list_of_the_disconnected_with_the_name_added_and_the_window_lets_nothing_go_by_itself(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, given);
    let picked: Rc<RefCell<Vec<Pick>>> = Rc::default();
    let heard = picked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                heard.borrow_mut().push(pick.clone());
            }
        })
    });
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_choice(Choice::Disconnect("gamma".to_string()), false, false, window, cx))).expect("the window is open");
    assert_eq!(
        *picked.borrow(),
        [Pick::ComputersDisconnected(vec!["alpha".to_string(), "gamma".to_string()])],
        "the list that was there, and the name after it: the shell lets the computer go when it takes the file up"
    );
}
