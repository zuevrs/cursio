//! `Copy settings path` (`build132_rex_small_parity` t2, b649): the palette finds it by the words a person would say, Return puts the path of the
//! settings file on the clipboard (what `config::config_path()` says, whole) and says so, the method is one for every way in, and a person's own
//! clipboard is replaced only by the path.
use super::door_tests::quiet_workspace;
use super::popover_kit::{drawn, window};
use super::*;
use crate::palette::Command;
use gpui_kit::{ClipboardItem, TestAppContext};
use std::{cell::RefCell, rc::Rc};

fn told(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<String>::new()));
    let ears = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                ears.borrow_mut().push(words.clone());
            }
        })
    });
    (heard, listening)
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

#[gpui_kit::test]
fn the_palette_finds_it_by_its_words_and_return_puts_the_path_on_the_clipboard_and_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let (heard, _listening) = told(cx, &workspace);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_one("copy settings path", window, cx))).unwrap();
    drawn(cx, handle, "palette-");
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"), "opening the list copies nothing");
    handle
        .update(cx, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx))
        .expect("the window is open");
    cx.run_until_parked();
    let path = clipboard(cx).expect("the path was copied");
    assert_eq!(path, crate::config::config_path().to_string_lossy(), "the file that the window reads and Settings writes, whole");
    assert_eq!(path, crate::config::config_path_text(), "and the one function of the config says it for every way in");
    assert!(!path.is_empty() && !path.contains('\n'), "one line: {path:?}");
    assert_eq!(*heard.borrow(), ["Copied the settings path"], "and it says so, once");
    assert!(workspace.read_with(cx, |ws, _| ws.palette.is_none()), "the list is put away by the pick");
}

#[gpui_kit::test]
fn the_row_is_a_command_without_keys_or_a_list_and_is_in_the_one_search(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    assert!(Command::ALL.contains(&Command::CopySettingsPath));
    assert_eq!(Command::CopySettingsPath.title(), "Copy settings path", "the palette reads in sentence case");
    assert_eq!(Command::CopySettingsPath.shortcut(), None);
    assert_eq!(Command::CopySettingsPath.key_id(), None, "it has no key of its own to change");
    assert!(!Command::CopySettingsPath.opens_a_list(), "a pick runs it");
    let entries = workspace.read_with(cx, |ws, cx| ws.palette_entries(cx));
    let row = entries.iter().find(|entry| entry.choice == crate::palette::Choice::Command(Command::CopySettingsPath)).expect("a row of the one search");
    assert_eq!(row.title, "Copy settings path");
}

#[gpui_kit::test]
fn the_method_and_the_command_are_one_and_leave_nothing_else_changed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let (heard, _listening) = told(cx, &workspace);
    handle.update(cx, |_, _, cx| workspace.update(cx, |ws, cx| ws.copy_settings_path(cx))).unwrap();
    let first = clipboard(cx).expect("copied");
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("another".to_string())));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::CopySettingsPath, window, cx))).unwrap();
    assert_eq!(clipboard(cx), Some(first), "the same path by either way");
    assert_eq!(heard.borrow().len(), 2);
    assert!(workspace.read_with(cx, |ws, _| ws.palette.is_none()), "no list was opened");
}
