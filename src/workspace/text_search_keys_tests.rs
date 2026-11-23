//! The key of the search of the text of the files, Shift-Command-F, and the row of the palette that stands for it: the one search opens at the text of the files (the
//! prefix `%`), the same key puts it away, and while the one search is open on another list the key changes it to this one. The window is GPUI's test platform with
//! the app's own keys and menus; nothing here reads a folder of a person's.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use crate::palette::goto::Narrow;
use crate::palette::Command;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, OwnedMenuItem, TestAppContext};
use std::time::Duration;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window with one tab of one stand-in pane that has the keyboard (a key is heard from where the keyboard is), with the app's own keys and menus.
fn open(cx: &mut TestAppContext) -> Opened {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        crate::app::set_menus(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        ws.active = 0;
        ws
    });
    settle(cx, handle);
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.focus_pane(1, window, cx))).expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// Whether the one search is open and what it is narrowed to; None while no palette is open.
fn narrowed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<(bool, Narrow)> {
    cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| (palette.read(cx).is_one(), palette.read(cx).narrowed())))
}

#[gpui_kit::test]
fn shift_cmd_f_opens_the_one_search_at_the_text_of_the_files_and_the_same_key_puts_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    assert_eq!(narrowed(cx, &view), None, "nothing is open to begin with");
    press(cx, handle, "cmd-shift-f");
    assert_eq!(narrowed(cx, &view), Some((true, Narrow::Text)), "the one search, narrowed to the text of the files");
    let said = cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).expect("the palette is open");
    assert!(said.contains("narrowed: Text in files\n"), "{said}");
    press(cx, handle, "cmd-shift-f");
    assert_eq!(narrowed(cx, &view), None, "the key that opened it puts it away");
}

#[gpui_kit::test]
fn while_the_one_search_is_open_on_another_list_the_key_changes_it_to_the_text_of_the_files(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    press(cx, handle, "cmd-shift-s");
    assert_eq!(narrowed(cx, &view), Some((true, Narrow::Agents)), "the sessions are open");
    press(cx, handle, "cmd-shift-f");
    assert_eq!(narrowed(cx, &view), Some((true, Narrow::Text)), "the key changes the list that is open and does not close it");
    press(cx, handle, "cmd-shift-s");
    assert_eq!(narrowed(cx, &view), Some((true, Narrow::Agents)), "and the sessions' key changes it back");
}

#[gpui_kit::test]
fn the_row_of_the_palette_the_key_and_the_line_of_the_edit_menu_are_one_command(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::SearchInFiles).count(), 1);
    assert_eq!(Command::SearchInFiles.title(), "Search in files");
    assert_eq!(Command::SearchInFiles.key_id(), Some("search-in-files"));
    assert_eq!(Command::SearchInFiles.shortcut(), Some("\u{21e7}\u{2318}F"));
    assert!(crate::keymap::table::row_of("search-in-files").is_some_and(|row| row.rebindable && !row.quiet && row.default_chords() == ["cmd-shift-f"]));
    // The row is in the one search for the words a person would say, and a pick runs the same command as the key.
    let entries = view.read_with(cx, |ws, cx| ws.palette_entries(cx));
    assert!(entries.iter().any(|entry| entry.choice == crate::palette::Choice::Command(Command::SearchInFiles)), "a row of the one search");
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::SearchInFiles, window, cx))).unwrap();
    settle(cx, handle);
    assert_eq!(narrowed(cx, &view), Some((true, Narrow::Text)));
    // The Edit menu has the line, and it sends the action that the key sends.
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let edit = menus.iter().find(|menu| menu.name.as_ref() == "Edit").expect("the Edit menu");
    assert!(
        edit.items.iter().any(|item| matches!(item, OwnedMenuItem::Action { name, action, .. } if name.as_str() == "Search in Files\u{2026}" && action.partial_eq(&SearchInFiles))),
        "a line of the Edit menu"
    );
}

/// The words that stand on the screen of the stand-in pane, all of them selected, as a drag over them would leave them.
fn select_on_the_screen(cx: &mut TestAppContext, view: &Entity<Workspace>, text: &str) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, _| {
            Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), text.as_bytes());
            terminal.select_all();
        });
    });
}

/// The first line of what the open palette says of itself: its query and how many rows it has.
fn first_line(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    let said = cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).expect("the palette is open");
    said.lines().next().unwrap_or_default().to_string()
}

#[gpui_kit::test]
fn the_words_selected_in_the_pane_with_the_keyboard_are_what_the_search_of_the_files_opens_with(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    // Nothing is selected: the search opens with nothing after its prefix, as it did.
    press(cx, handle, "cmd-shift-f");
    assert!(first_line(cx, &view).contains("query \"%\""), "{}", first_line(cx, &view));
    press(cx, handle, "cmd-shift-f");
    assert_eq!(narrowed(cx, &view), None);
    // Words are selected on the screen of the pane: the first line of them, with the white space at both ends taken off, is already typed.
    select_on_the_screen(cx, &view, "  the_needle_fn(arg)  \r\nsecond line\r\n");
    press(cx, handle, "cmd-shift-f");
    assert!(first_line(cx, &view).contains("query \"%the_needle_fn(arg)\""), "{}", first_line(cx, &view));
    // The same key puts it away again.
    press(cx, handle, "cmd-shift-f");
    assert_eq!(narrowed(cx, &view), None);
    // With the one search open on another list the key only changes the list: the selection is not put into what the person typed there.
    press(cx, handle, "cmd-shift-s");
    press(cx, handle, "cmd-shift-f");
    assert!(first_line(cx, &view).contains("query \"%\""), "{}", first_line(cx, &view));
}

#[test]
fn what_is_selected_is_words_to_look_for_only_when_they_are_worth_looking_for() {
    use super::palette::seed_of;
    assert_eq!(seed_of("  the_needle_fn(arg)  \nsecond line"), "the_needle_fn(arg)", "the first line, trimmed at both ends");
    assert_eq!(seed_of("\n\n   \n  a later line\nand more"), "a later line", "blank lines are passed over");
    assert_eq!(seed_of("a phrase with   spaces inside"), "a phrase with   spaces inside", "what is inside a line is as it was");
    assert_eq!(seed_of(""), "");
    assert_eq!(seed_of("  \n \t "), "", "white space is no words");
    assert_eq!(seed_of("x"), "", "one letter is in nearly every line, and the search does not look for it");
    assert_eq!(seed_of("ab"), "ab", "two are looked for");
    // A long line is cut whole: at 120 characters, never in the middle of a family of emoji (seven characters each) or with the space that came before the cut at its end.
    assert_eq!(seed_of(&"a".repeat(300)).chars().count(), 120);
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let cut = seed_of(&family.repeat(40));
    assert!(cut.chars().count() <= 120 && cut.chars().count().is_multiple_of(7) && !cut.is_empty(), "{} characters", cut.chars().count());
    let spaced = format!("{} tail of the line", "w".repeat(119));
    assert_eq!(seed_of(&spaced), "w".repeat(119), "no space is left at the end of the cut");
}
