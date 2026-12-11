//! The Command line row of the Terminal page on a Windows (b3095): Cursio makes no link there, so the row says where the `cursio` of the PATH is, or that the PATH has none and where this program is,
//! as `cursio doctor` does, and has no button. A made-up Windows (`command_link::world`) draws it on any system, with no real PATH, folder or shell.

use super::*;
use crate::command_link::world::{Made, World};
use crate::testkit::command_link::world::choose;
use crate::command_link::windows_words;

/// A window on the Terminal page of this made-up computer.
fn on_terminal(cx: &mut TestAppContext, made: Made) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    choose(made);
    settings_window(cx, Page::Terminal, &Config::default())
}

/// The words under the title of the row as the page draws them, how many buttons it has, and what a script reads of it. (The row was found as the first under the heading `Commands`; the head of a group is
/// the quiet name of its rows inside `More` now, so the row is found by its title: rule 8, a pin of look deleted.)
fn the_row(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> (String, usize, String) {
    drawn(cx, handle);
    let words = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                let items = flat_items(view.items(Page::Terminal, window, cx));
                let Some(Item::Row(row)) = items.iter().find(|item| matches!(item, Item::Row(row) if row.title == "Command line")) else { panic!("the page has the row `Command line`") };
                row.detail.as_ref().map(|(words, _)| words.to_string()).unwrap_or_default()
            })
        })
        .expect("the window is open");
    let row = cx.update(|cx| view.read(cx).command_line.view());
    (words, row.presses.len(), row.describe)
}

#[gpui_kit::test]
fn on_a_windows_the_row_says_what_cursio_doctor_says_of_its_path_and_has_nothing_to_press(cx: &mut TestAppContext) {
    for made in [Made::Windows, Made::WindowsOnPath] {
        let facts = World::made_up(made).windows().cloned().expect("a made-up Windows has the facts of one");
        let (_guard, handle, view) = on_terminal(cx, made);
        let (words, buttons, _) = the_row(cx, handle, &view);
        assert_eq!(words, windows_words(&facts), "{made:?}");
        assert_eq!(buttons, 0, "{made:?}: Cursio makes no link on a Windows, so there is nothing to press");
        for mac in ["Applications", "New-Item", "SymbolicLink"] {
            assert!(!words.contains(mac), "{made:?}: the words of a Mac are not for a Windows: {words:?}");
        }
    }
}

#[gpui_kit::test]
fn the_two_windows_are_told_apart_by_the_row_and_by_what_a_script_reads_of_it(cx: &mut TestAppContext) {
    // One window at a time: the lock of the windows is taken again by the next `on_terminal`, so the first window and its guard are let go of before it (two guards of one thread wait for each other for ever).
    let (without, said_without) = {
        let (_guard, handle, view) = on_terminal(cx, Made::Windows);
        let (words, _, said) = the_row(cx, handle, &view);
        (words, said)
    };
    let (with, said_with) = {
        let (_guard, handle, view) = on_terminal(cx, Made::WindowsOnPath);
        let (words, _, said) = the_row(cx, handle, &view);
        (words, said)
    };
    assert_ne!(without, with, "the row of a PATH that has a cursio is not the row of one that has none");
    assert_ne!(said_without, said_with, "a script tells them apart");
}
