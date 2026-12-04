//! `Go to recent folder...` in a window: Command-G where the shell of the pane waits for a command opens a list of the folders of the panes and of the last commands, and the
//! folder that is picked is gone to by that pane (one line typed into it: the line being typed put away, `cd`, the folder, Return). GPUI's test platform: the panes are stand-ins whose
//! sessions are closed (what a pane was asked to send is read from its `Terminal`), the record of commands is the window's own, in memory, and the folders are made in a folder of the
//! test's own. No shell, no agent and no pty is used.

use super::float_window_tests::{run, settle};
use super::recent_path_list::{NO_FOLDERS, folders_not_here};
use super::recent_paths_window_tests::{fresh, give_the_keyboard, palette_is_open, place, press, said, sent_to, set_folder, teach, the_keyboard_is_in, titles};
use super::*;
use gpui_kit::TestAppContext;

/// What the pane `id` is told to send to make its shell go to `folder`.
fn line_for(folder: &Path) -> Vec<u8> {
    crate::recent_paths::cd_input(folder).expect("a plain folder").into_bytes()
}

/// The program in front of the pane `id`, as the window learned it (`Terminal::process`): none is a shell at its prompt.
fn put_in_front(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId, program: Option<&str>) {
    let (terminal, view) = cx.update(|cx| (workspace.read(cx).panes[&id].terminal.clone(), workspace.read(cx).panes[&id].view.clone()));
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.process = program.map(str::to_string);
            cx.notify();
        });
        view.update(cx, |_, cx| cx.notify());
    });
    settle(cx, handle);
}

fn find_is_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&id].view.read(cx).find.is_some())
}

fn offered(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::GoToRecentDirectory)))
}

#[gpui_kit::test]
fn the_key_lists_the_folders_of_the_pane_and_of_the_last_commands_and_no_file(cx: &mut TestAppContext) {
    let place = place("recent-dirs-list");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    press(cx, handle, "cmd-g");
    assert!(palette_is_open(cx, &workspace), "Command-G at a prompt opens the list: {}", said(cx, &workspace));
    assert_eq!(
        titles(cx, &workspace),
        ["work app/".to_string(), "plain/".to_string()],
        "the folder of the pane, then the folder that the last command was run in; the file that a command named is not a folder, and the one that is not there is gone"
    );
}

#[gpui_kit::test]
fn return_makes_the_pane_that_had_the_keyboard_go_there_with_one_line_and_the_other_pane_is_told_nothing(cx: &mut TestAppContext) {
    let place = place("recent-dirs-go");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    press(cx, handle, "cmd-g");
    press(cx, handle, "down");
    press(cx, handle, "enter");
    assert_eq!(sent_to(cx, &workspace, 1), [line_for(&place.plain)], "one line: what was being typed is put away, then `cd` to the folder whole, and Return");
    assert!(sent_to(cx, &workspace, 2).is_empty(), "the other pane was told nothing");
    assert!(!palette_is_open(cx, &workspace), "the list is put away by the pick");
    assert!(the_keyboard_is_in(cx, handle, &workspace, 1), "and the keyboard is back in the pane");
}

#[gpui_kit::test]
fn a_folder_with_a_blank_in_its_name_is_gone_to_as_one_word(cx: &mut TestAppContext) {
    let place = place("recent-dirs-blank");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    press(cx, handle, "cmd-g");
    press(cx, handle, "enter");
    let line = String::from_utf8(sent_to(cx, &workspace, 1).concat()).expect("text");
    assert_eq!(line.as_bytes(), line_for(&place.work).as_slice());
    assert!(line.contains(&crate::view::shell_quote(&place.work.to_string_lossy()).expect("no control character")), "the folder is quoted for the shell, whole: {line:?}");
}

#[gpui_kit::test]
fn the_pane_that_has_the_keyboard_is_the_one_that_goes(cx: &mut TestAppContext) {
    let place = place("recent-dirs-focus");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    set_folder(cx, &workspace, 2, Some(place.plain.clone()));
    give_the_keyboard(cx, handle, &workspace, 2);
    press(cx, handle, "cmd-g");
    press(cx, handle, "down");
    press(cx, handle, "enter");
    assert_eq!(sent_to(cx, &workspace, 2), [line_for(&place.work)], "pane 2 had the keyboard: it goes to the second row, the folder of pane 1");
    assert!(sent_to(cx, &workspace, 1).is_empty());
}

#[gpui_kit::test]
fn where_a_program_is_in_front_the_key_is_not_the_list_and_the_command_is_not_offered_and_a_shell_again_has_both(cx: &mut TestAppContext) {
    let place = place("recent-dirs-program");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    assert!(offered(cx, &workspace), "at a prompt the palette lists the command");
    put_in_front(cx, handle, &workspace, 1, Some("vim"));
    assert!(!offered(cx, &workspace), "a program that is no shell would read the line as its own keys");
    press(cx, handle, "cmd-g");
    assert!(!palette_is_open(cx, &workspace), "and Command-G is not the list's there");
    assert!(find_is_open(cx, &workspace, 1), "it is Find next's, as it was: with no bar open it opens one");
    assert!(sent_to(cx, &workspace, 1).is_empty());
    run(cx, handle, &workspace, |ws, window, cx| {
        let view = ws.panes[&1].view.clone();
        view.update(cx, |view, cx| view.close_find(window, cx));
    });
    put_in_front(cx, handle, &workspace, 1, Some("zsh"));
    assert!(offered(cx, &workspace), "a shell in front is a prompt");
    press(cx, handle, "cmd-g");
    assert!(palette_is_open(cx, &workspace), "the key is the list's again");
}

#[gpui_kit::test]
fn a_program_that_comes_in_front_while_the_list_is_open_is_typed_nothing_and_the_pane_says_so(cx: &mut TestAppContext) {
    let place = place("recent-dirs-late");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    press(cx, handle, "cmd-g");
    put_in_front(cx, handle, &workspace, 1, Some("vim"));
    press(cx, handle, "enter");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "nothing was typed into the program");
    let note = cx.update(|cx| workspace.read(cx).panes[&1].note.as_ref().map(|note| note.bad));
    assert_eq!(note, Some(true), "the pane says that it was not done, as a trouble");
    assert!(the_keyboard_is_in(cx, handle, &workspace, 1));
}

#[gpui_kit::test]
fn a_find_bar_that_is_open_keeps_command_g_for_find_next_and_the_list_is_back_when_the_bar_is_closed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = fresh(cx);
    press(cx, handle, "cmd-f");
    assert!(find_is_open(cx, &workspace, 1), "the bar is open");
    give_the_keyboard(cx, handle, &workspace, 1);
    press(cx, handle, "cmd-g");
    assert!(!palette_is_open(cx, &workspace), "with a bar open the key steps through the matches, as it always did");
    assert!(find_is_open(cx, &workspace, 1), "and the bar is still open");
    run(cx, handle, &workspace, |ws, window, cx| {
        let view = ws.panes[&1].view.clone();
        view.update(cx, |view, cx| view.close_find(window, cx));
    });
    assert!(!find_is_open(cx, &workspace, 1));
    press(cx, handle, "cmd-g");
    assert!(palette_is_open(cx, &workspace), "the bar is closed: the key is the list's");
}

#[gpui_kit::test]
fn the_switch_of_the_recent_paths_is_the_other_lists_and_this_one_still_has_the_folders_of_the_commands(cx: &mut TestAppContext) {
    let place = place("recent-dirs-switch");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.terminal.recent_paths = false));
    press(cx, handle, "cmd-g");
    assert_eq!(titles(cx, &workspace), ["work app/".to_string(), "plain/".to_string()], "`Show recently used paths` is for `Insert recent path\u{2026}`");
}

#[gpui_kit::test]
fn a_window_that_has_no_recent_folder_says_so_and_picking_types_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = fresh(cx);
    press(cx, handle, "cmd-g");
    let told = said(cx, &workspace);
    assert!(told.contains("0 results") && told.contains(NO_FOLDERS), "{told}");
    press(cx, handle, "enter");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "there is no row to pick");
}

#[gpui_kit::test]
fn a_window_of_another_computer_lists_none_of_this_macs_folders_and_does_not_offer_the_command(cx: &mut TestAppContext) {
    let place = place("recent-dirs-computer");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("box".to_string())));
    assert!(!offered(cx, &workspace), "the palette does not list it");
    press(cx, handle, "cmd-g");
    let told = said(cx, &workspace);
    assert!(told.contains("0 results") && told.contains(&folders_not_here()), "{told}");
}
