//! The palette command `Enable secure keyboard entry` (`Disable ...` while the key is on): it is in the list with that title and the words that find it, its row shows a check
//! while the key is on, and running it asks the shell to write the key the other way round (the shell writes it as a switch of Settings does:
//! `Pick::SecureKeyboardEntry`). The window is GPUI's test platform; the pane is a stand-in, as in the other window tests of the workspace.
use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::config_edit::Pick;
use crate::palette::Show;
use gpui_kit::TestAppContext;
use std::{cell::RefCell, rc::Rc};

#[test]
fn the_command_is_in_the_list_with_its_title_its_words_and_no_key_of_its_own() {
    assert!(Command::ALL.contains(&Command::ToggleSecureKeyboardEntry), "it is a row of the palette");
    // build104 t2: the title says the state the command goes to: `Enable ...` while the key is off, `Disable ...` while it is on.
    assert_eq!(Command::ToggleSecureKeyboardEntry.title(), "Enable secure keyboard entry");
    assert_eq!(Command::ALL.iter().filter(|command| command.title() == "Enable secure keyboard entry").count(), 1, "one row");
    let words = Command::ToggleSecureKeyboardEntry.keywords();
    for word in ["secure", "keyboard", "password", "keylogger"] {
        assert!(words.contains(word), "{word} finds it: {words}");
    }
    assert_eq!(Command::ToggleSecureKeyboardEntry.shortcut(), None, "a key of its own is not given to it");
}

#[gpui_kit::test]
fn the_row_shows_a_check_while_the_key_is_on_and_running_it_asks_for_the_key_the_other_way_round(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let asked = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let heard = asked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                heard.borrow_mut().push(pick.clone());
            }
        })
    });
    let shown = |cx: &mut TestAppContext| workspace.read_with(cx, |ws, _| ws.command_entry(Command::ToggleSecureKeyboardEntry, &[]).show);
    assert_eq!(shown(cx), Show::Nothing, "the key is off unless the file says it is on");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ToggleSecureKeyboardEntry, window, cx))).unwrap();
    assert_eq!(*asked.borrow(), [Pick::SecureKeyboardEntry(true)], "off: the shell is asked to turn it on");
    workspace.update(cx, |ws, cx| ws.apply_config(&Config { secure_keyboard_entry: true, ..Config::default() }, cx));
    assert_eq!(shown(cx), Show::On, "the file says it is on: the row has its check");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ToggleSecureKeyboardEntry, window, cx))).unwrap();
    assert_eq!(*asked.borrow(), [Pick::SecureKeyboardEntry(true), Pick::SecureKeyboardEntry(false)], "on: the shell is asked to turn it off");
}
