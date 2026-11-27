//! `Disconnect` and `Connect` on the Computers page (`computers_disconnected`, b4147): a computer that is held has `Disconnect` among the buttons under its line and a press asks for the list of the disconnected with
//! its name added; one that is on the list says `Disconnected` where its word stands, has `Connect` on its line in place of `Check` and no `Open`, and a press on `Connect` asks the window for it as `Open` does. What the
//! window does with the list is `shell/disconnect_tests.rs`, the state machine is `machines/presence_tests.rs`.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Two computers that were added, with these names on the list of the disconnected.
fn two_computers(disconnected: &[&str]) -> Config {
    let mut config = Config::default();
    for name in ["box", "attic"] {
        config.machines.push(config::MachineConfig { name: name.into(), host: format!("me@{name}.example"), command: None, ssh_args: Vec::new(), watch: false });
    }
    config.computers_disconnected = disconnected.iter().map(|name| name.to_string()).collect();
    config
}

/// The names that the window was asked to open, in order.
fn asked_to_open(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let asked = Rc::new(RefCell::new(Vec::<String>::new()));
    let heard = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::OpenMachine(name) = event {
                heard.borrow_mut().push(name.clone());
            }
        })
    });
    (asked, listening)
}

#[gpui_kit::test]
fn a_computer_that_is_held_has_a_disconnect_button_under_its_line_and_a_press_asks_for_the_list_with_its_name_added(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &two_computers(&["box"]));
    let (picked, _listening) = listen(cx, &view);
    // `attic` is not on the list: its line has no button of this kind until it is pressed open, and then it has `Disconnect` and no `Connect`.
    assert!(!drawn(cx, handle).has("disconnect-machine-1"));
    click(cx, handle, "machine-row-1");
    let opened = drawn(cx, handle);
    assert!(opened.has("disconnect-machine-1") && !opened.has("connect-machine-1"), "{:?}", opened.0.keys().collect::<Vec<_>>());
    click(cx, handle, "disconnect-machine-1");
    assert_eq!(*picked.borrow(), [Pick::ComputersDisconnected(vec!["box".to_string(), "attic".to_string()])], "the list that was there, and the name after it");
}

#[gpui_kit::test]
fn a_computer_that_is_disconnected_says_so_where_its_word_stands_and_has_connect_in_place_of_check_and_open(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &two_computers(&["attic"]));
    let (picked, _listening) = listen(cx, &view);
    let (asked, _heard) = asked_to_open(cx, &view);
    // `box` was never asked and has `Check`; `attic` is disconnected: its word, and `Connect` where `Check` would be.
    assert!(said(cx, &view).contains("box: not asked") && said(cx, &view).contains("attic: Disconnected"), "{}", said(cx, &view));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("try-machine-0") && !boxes.has("try-machine-1"), "a computer that is held may be checked, one that is not has nothing to check");
    assert!(boxes.has("connect-machine-1") && !boxes.has("connect-machine-0"));
    assert!(boxes.has("machine-state-1"), "its word stands on its line");

    // Pressed open it has no `Open` and no `Disconnect` whatever it said when it was last asked: nothing of it is held.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.standing.insert("attic".into(), Standing::Reached(None));
            cx.notify();
        });
    })
    .unwrap();
    assert!(said(cx, &view).contains("attic: Disconnected"), "what it said when it was asked does not say that it is held: {}", said(cx, &view));
    click(cx, handle, "machine-row-1");
    let opened = drawn(cx, handle);
    for gone in ["open-machine-1", "more-machine-1", "disconnect-machine-1"] {
        assert!(!opened.has(gone), "{gone} is for a computer that is held");
    }

    // `Connect` asks the window for the computer as `Open` does, and writes nothing itself: the window takes its name off the list when it connects.
    click(cx, handle, "connect-machine-1");
    assert_eq!(*asked.borrow(), ["attic"]);
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_word_of_a_disconnected_computer_goes_when_the_list_does_not_name_it_any_more(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &two_computers(&["attic"]));
    assert!(said(cx, &view).contains("attic: Disconnected"));
    // The file was saved without the name (the window connected it): the page is told of the file as it is told of any save.
    let config = two_computers(&[]);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
    assert!(said(cx, &view).contains("attic: not asked"), "{}", said(cx, &view));
    assert!(!drawn(cx, handle).has("connect-machine-1"));
}
