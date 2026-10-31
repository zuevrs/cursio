//! `Copy version info` (build104, t4): the palette finds it by the words a person would say, Return puts the ONE line on the clipboard (the line that
//! `version_info` makes, which has the bytes of `--version` and `--build` in it) and says so; the Help menu's action comes to the same method; and
//! a person's own clipboard is replaced only by the line.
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
fn the_palette_finds_it_by_its_words_and_return_puts_one_line_on_the_clipboard_and_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let (heard, _listening) = told(cx, &workspace);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    // The words a person says for it, in the one search.
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_one("copy version", window, cx))).unwrap();
    drawn(cx, handle, "palette-");
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"), "opening the list copies nothing");
    handle
        .update(cx, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx))
        .expect("the window is open");
    cx.run_until_parked();
    let line = clipboard(cx).expect("the line was copied");
    assert_eq!(line, crate::version_info::copy_line(), "the one function says it");
    assert!(line.starts_with("Cursio ") && !line.contains('\n') && line.contains(&format!("(build {})", crate::BUILD)), "{line}");
    assert_eq!(*heard.borrow(), ["Copied the version info"], "and it says so, once");
    assert!(workspace.read_with(cx, |ws, _| ws.palette.is_none()), "the list is put away by the pick");
}

#[gpui_kit::test]
fn the_row_is_a_command_without_keys_or_a_list_and_is_in_the_one_search(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    assert!(Command::ALL.contains(&Command::CopyVersionInfo));
    assert_eq!(Command::CopyVersionInfo.title(), "Copy version info", "the palette reads in sentence case; the Help menu has the Title Case of the menu bar");
    assert_eq!(Command::CopyVersionInfo.shortcut(), None);
    assert_eq!(Command::CopyVersionInfo.key_id(), None, "it has no key of its own to change");
    assert!(!Command::CopyVersionInfo.opens_a_list(), "a pick runs it");
    let entries = workspace.read_with(cx, |ws, cx| ws.palette_entries(cx));
    let row = entries.iter().find(|entry| entry.choice == crate::palette::Choice::Command(Command::CopyVersionInfo)).expect("a row of the one search");
    assert_eq!(row.title, "Copy version info");
}

#[gpui_kit::test]
fn the_method_of_the_menu_and_of_the_palette_is_one_and_leaves_nothing_else_changed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let (heard, _listening) = told(cx, &workspace);
    // The Help menu's item reaches the window through `Shell::copy_version_info`, which asks this method: asked twice it copies the same line twice.
    handle.update(cx, |_, _, cx| workspace.update(cx, |ws, cx| ws.copy_version_info(cx))).unwrap();
    let first = clipboard(cx).expect("copied");
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("another".to_string())));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::CopyVersionInfo, window, cx))).unwrap();
    assert_eq!(clipboard(cx), Some(first), "the same line by either way");
    assert_eq!(heard.borrow().len(), 2);
    assert!(workspace.read_with(cx, |ws, _| ws.palette.is_none()), "no list was opened");
}
