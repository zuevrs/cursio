//! `Open a link on the screen...` in a window of GPUI's test platform (b3628): Shift-Command-H lists the links that the screen of the Terminal with the keyboard shows, the one nearest
//! the foot first, and what is typed narrows the list; Return opens the one it is on as a Command-click on it would (an address goes to the system) and the keyboard is back in the pane; a
//! screen with no link has the list with its sentence; a pane whose program is the way to another computer lists the addresses and none of its paths; and a Thread has no screen to read.
//! The panes are stand-ins whose sessions are closed and the system's browser is the test platform's, which keeps the address it was given: no shell, no agent and no pty is used.

use super::float_window_tests::{Scene, open, run, settle};
use super::*;
use crate::palette::{Choice, Command};
use crate::testkit::scratch::Scratch;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A folder with the files that a screen can name.
fn folder(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = crate::os_fs::canonical(scratch.create()).expect("the folder is there");
    std::fs::create_dir_all(root.join("out")).expect("a folder");
    std::fs::write(root.join("out/a.png"), "x").expect("a file");
    std::fs::write(root.join("notes.md"), "x").expect("a file");
    (scratch, root)
}

/// The window of two tabs, a Terminal in each, the keyboard in the first: pane 1 runs in `folder` (as this program) and its screen shows `text`.
fn scene(cx: &mut TestAppContext, folder: &Path, program: Option<&str>, text: &str) -> Scene {
    let scene = open(cx, &[&[1], &[2]]);
    let (_, handle, workspace) = &scene;
    let terminal = cx.update(|cx| workspace.read(cx).panes[&1].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            terminal.cwd = Some(folder.to_path_buf());
            terminal.process = program.map(str::to_string);
            Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), text.as_bytes());
        })
    });
    run(cx, *handle, workspace, |ws, window, cx| ws.focus_pane(1, window, cx));
    scene
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

fn said(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).palette.clone().map(|palette| palette.read(cx).describe(cx)).unwrap_or_default())
}

/// The rows of the list that is open, by their titles, the first row first.
fn titles(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    let told = said(cx, workspace);
    assert!(!told.is_empty(), "a list is open");
    // A line of the description is two blanks, `>` for the row the keys are on or a blank, a blank, and the title.
    told.lines().skip(1).filter(|line| !line.trim_start().starts_with("nothing:")).map(|line| line.get(4..).unwrap_or_default().to_string()).collect()
}

fn palette_is_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).palette.is_some())
}

fn the_keyboard_is_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) -> bool {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).panes[&id].focus_handle(cx).is_focused(window)).expect("the window is open")
}

fn note(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Option<(String, bool)> {
    cx.update(|cx| workspace.read(cx).panes.get(&id).and_then(|pane| pane.note.as_ref().map(|note| (note.text.clone(), note.bad))))
}

const TWO_LINES: &str = "see https://example.com/a and notes.md:3\r\nthen out/a.png and https://docs.example.com/b\r\n";

#[gpui_kit::test]
fn the_key_lists_the_links_of_the_screen_nearest_the_foot_first_and_the_first_row_is_chosen(cx: &mut TestAppContext) {
    let (_scratch, root) = folder("screen-links-list");
    let (_guard, handle, workspace) = scene(cx, &root, None, TWO_LINES);
    press(cx, handle, "cmd-shift-h");
    assert_eq!(
        titles(cx, &workspace),
        ["https://docs.example.com/b", "out/a.png", "notes.md:3", "https://example.com/a"].map(String::from),
        "the last line's links first (the later one of a line before the earlier), then the line above it"
    );
    assert!(said(cx, &workspace).contains("> https://docs.example.com/b"), "the first row is the one the keys are on: {}", said(cx, &workspace));
}

#[gpui_kit::test]
fn return_opens_the_first_row_as_a_click_does_and_the_keyboard_goes_back_to_the_pane(cx: &mut TestAppContext) {
    let (_scratch, root) = folder("screen-links-return");
    let (_guard, handle, workspace) = scene(cx, &root, None, TWO_LINES);
    press(cx, handle, "cmd-shift-h");
    assert_eq!(cx.opened_url(), None, "the list alone opens nothing");
    press(cx, handle, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some("https://docs.example.com/b"), "the link nearest the foot is the one that was opened");
    assert!(!palette_is_open(cx, &workspace), "the list is put away by the pick");
    assert!(the_keyboard_is_in(cx, handle, &workspace, 1), "and the keyboard is back in the pane");
    let sent = cx.update(|cx| workspace.read(cx).panes[&1].terminal.read(cx).written_bytes());
    assert!(sent.is_empty(), "the program that printed the link was sent nothing: {sent:?}");
}

#[gpui_kit::test]
fn what_is_typed_narrows_the_list_by_the_words_and_the_one_left_is_opened(cx: &mut TestAppContext) {
    let (_scratch, root) = folder("screen-links-type");
    let (_guard, handle, workspace) = scene(cx, &root, None, "one https://example.com/a\r\ntwo https://docs.example.org/guide\r\n");
    press(cx, handle, "cmd-shift-h");
    assert_eq!(titles(cx, &workspace).len(), 2);
    press(cx, handle, "e x a m p l e . c o m");
    assert_eq!(titles(cx, &workspace), ["https://example.com/a".to_string()], "only the link that has the words");
    press(cx, handle, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/a"));
}

#[gpui_kit::test]
fn a_screen_with_no_link_opens_the_list_with_its_sentence_and_nothing_to_pick(cx: &mut TestAppContext) {
    let (_scratch, root) = folder("screen-links-none");
    let (_guard, handle, workspace) = scene(cx, &root, None, "nothing here but words\r\nand out/gone.png that is not there\r\n");
    press(cx, handle, "cmd-shift-h");
    let told = said(cx, &workspace);
    assert!(told.contains("0 results"), "no row: {told}");
    assert!(told.contains("nothing: "), "the list says why it is empty: {told}");
    press(cx, handle, "enter");
    assert_eq!(cx.opened_url(), None, "Return on an empty list opens nothing");
}

#[gpui_kit::test]
fn a_pane_whose_program_is_the_way_to_another_computer_lists_the_addresses_and_none_of_its_paths(cx: &mut TestAppContext) {
    let (_scratch, root) = folder("screen-links-far");
    let (_guard, handle, workspace) = scene(cx, &root, Some("ssh"), "out/a.png and https://example.com/x and notes.md\r\n");
    press(cx, handle, "cmd-shift-h");
    assert_eq!(
        titles(cx, &workspace),
        ["https://example.com/x".to_string()],
        "the paths on the screen are that computer's: a file of the same name here is not the one they mean"
    );
}

#[gpui_kit::test]
fn a_thread_has_no_screen_to_read_so_the_palette_does_not_list_the_command_and_the_key_says_so(cx: &mut TestAppContext) {
    let (_scratch, root) = folder("screen-links-thread");
    let (_guard, handle, workspace) = scene(cx, &root, None, TWO_LINES);
    let listed = |cx: &mut TestAppContext| -> bool {
        let entries = cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open");
        entries.iter().any(|entry| entry.choice == Choice::Command(Command::OpenScreenLink))
    };
    assert!(listed(cx), "a Terminal in front has a screen of links");
    // The second tab's pane begins a conversation: it shows a Thread.
    let conversation = [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: "/w/2".into(), ready: true, session: Some("screen-links-test-2".into()) },
    ];
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&2].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&conversation, cx));
    });
    run(cx, handle, &workspace, |ws, window, cx| {
        ws.active = 1;
        ws.focus_current(window, cx);
    });
    assert!(cx.update(|cx| workspace.read(cx).panes[&2].shows_chat()), "the second pane is a Thread");
    assert!(!listed(cx), "a Thread in front has no screen of links");
    // The key still reaches the window, which says what is wrong in the pane's corner and opens no list.
    press(cx, handle, "cmd-shift-h");
    assert!(!palette_is_open(cx, &workspace), "no list for a Thread");
    assert!(note(cx, &workspace, 2).is_some_and(|said| !said.1), "the corner says so, and it is no fault");
}
