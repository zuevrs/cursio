//! What a window on another Computer says about the commands that are this Mac's own (`Command::this_macs_own`: the dialogs, the folders by path, the command line, the sessions of this Mac's
//! server): their rows stay in the palette, quiet, with the one reason of the table (`Reason::ThisMacOnly`), a press of one says the same words in the pane in front and starts nothing (Join a
//! session says where the sessions of that computer are joined, in words of its own), and Find a file says why while the Computer has not told its files yet
//! (`Reason::FindFileNotConnected`). What the tests compare is the table's own sentence and never a wording of it.

use super::*;
use crate::palette::{Choice, Entry, Show};
use crate::reasons::{Reason, Spot};
use gpui_kit::TestAppContext;

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::popover_kit::window;

/// The commands that work on this Mac and on no other, as the palette keeps them.
const OWN: [Command; 6] =
    [Command::OpenFolder, Command::OpenRepository, Command::InstallCommandLine, Command::GoToFolderInNewTab, Command::ImportThread, Command::JoinSession];

/// The row of `command` among the lines of the palette now.
fn row(ws: &Workspace, command: Command, cx: &gpui_kit::App) -> Option<Entry> {
    ws.palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(command))
}

#[test]
fn only_what_works_on_this_mac_alone_is_this_macs_own() {
    for command in OWN {
        assert!(command.this_macs_own(), "{command:?}");
    }
    // What works wherever the window is, or has more to ask of the window than where it is, is none of them.
    for command in [Command::NewTab, Command::FindFile, Command::OpenSettings, Command::GoToDirectory, Command::InsertRecentPath] {
        assert!(!command.this_macs_own(), "{command:?}");
    }
}

#[gpui_kit::test]
fn in_the_window_of_a_computer_each_command_of_this_mac_is_a_quiet_row_that_says_why_and_its_press_says_it_too(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            tab_of(ws, &[1], "shell", window, cx);
            for command in OWN {
                let here = row(ws, command, cx).unwrap_or_else(|| panic!("{command:?} is a row of the palette of this Mac"));
                assert_ne!(here.show, Show::Off, "{command:?} is a live row in the window of this Mac");
            }
            ws.machine = Some("elsewhere".to_string());
            for command in OWN {
                let there = row(ws, command, cx).unwrap_or_else(|| panic!("{command:?} stays in the window of a computer"));
                assert_eq!(there.show, Show::Off, "{command:?} is quiet there");
                assert_eq!(there.detail.as_deref(), Some(Reason::ThisMacOnly.at(Spot::Row)), "{command:?} says why");
                // The press says the same reason in the pane in front, and starts nothing.
                if let Some(pane) = ws.panes.get_mut(&1) {
                    pane.note = None;
                }
                let tabs = ws.tabs.len();
                ws.run_command(command, window, cx);
                let said = ws.notes_for_test();
                if command == Command::JoinSession {
                    // It says where the sessions of that computer are joined, in words of its own that name the computer, and not the shared line.
                    assert!(said.len() == 1 && said[0].contains("elsewhere") && said[0] != Reason::ThisMacOnly.at(Spot::Notice), "{command:?}: the press says its own words: {said:?}");
                } else {
                    assert_eq!(said, [Reason::ThisMacOnly.at(Spot::Notice)], "{command:?}: the press says why");
                }
                assert_eq!(ws.tabs.len(), tabs, "{command:?}: and opens nothing");
            }
        })
    })
    .expect("the window is open");
    assert!(!cx.did_prompt_for_paths(), "no dialog of the system was asked for in the window of a computer");
}

#[gpui_kit::test]
fn find_a_file_in_a_window_of_a_computer_that_has_not_told_its_files_says_why_and_opens_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, quiet_workspace);
    let (said, opened) = cx
        .update_window(handle, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                tab_of(ws, &[1], "shell", window, cx);
                ws.machine = Some("elsewhere".to_string());
                let panel = ws.files.open;
                ws.find_file(window, cx);
                (ws.notes_for_test(), ws.files.open != panel)
            })
        })
        .expect("the window is open");
    assert_eq!(said, [Reason::FindFileNotConnected.at(Spot::Notice)], "the key was heard, and the pane says why it did nothing");
    assert!(!opened, "the panel was not opened for a search that has nothing to look through");
}
