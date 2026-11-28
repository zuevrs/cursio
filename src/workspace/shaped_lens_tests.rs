//! The palette's `Show output as tree` and `Show output as table` in a window of GPUI's test platform: each is listed only while the pane that has the
//! keyboard has a block whose command line is one that prints that shape (`cargo tree`, `ls -l` ...), runs on that block, and says so, quietly, in
//! that pane's corner when there is none or when what the block printed is none of the shapes the lens knows. What reads as a tree or a table is
//! pinned in `cmdblocks::shaped_tests`, and what each looks like in `view::shaped_lens_window_tests`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::osc::{self, Taps};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;

const TREE: &str = "cursio v0.1.0\n├── anyhow v1.0.80\n└── serde v1.0.200\n    └── serde_derive v1.0.200\n";
const LISTING: &str = "total 8\ndrwxr-xr-x   5 me  staff   160 Oct 30 12:01 src\n-rw-r--r--@  1 me  staff  1234 Oct  3  2025 Cargo.toml\n";

/// What a shell with marks says when `command` printed `output`: it began at `from`, and a prompt follows it.
pub(super) fn print(terminal: &Entity<Terminal>, command: &str, output: &str, from: u64, cx: &mut gpui_kit::App) {
    terminal.update(cx, |terminal, _| {
        let mut term = terminal.term.lock();
        let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
        osc::advance(&mut parser, &mut *term, &mut taps, None, format!("\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07{command}\r\n").as_bytes());
        taps.now = Some(from);
        osc::advance(&mut parser, &mut *term, &mut taps, None, b"\x1b]133;C\x07");
        osc::advance(&mut parser, &mut *term, &mut taps, None, output.replace('\n', "\r\n").as_bytes());
        taps.now = Some(from + 50);
        osc::advance(&mut parser, &mut *term, &mut taps, None, b"\x1b]133;D;0\x07\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07");
    });
}

pub(super) fn listed(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) -> bool {
    let entries = cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open");
    entries.iter().any(|entry| matches!(entry.choice, Choice::Command(found) if found == command))
}

/// What the corner of the pane says, and whether it is a trouble.
pub(super) fn corner(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| workspace.read(cx).panes[&91].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

/// What the person does: asks the window for the command.
pub(super) fn ask(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(command, window, cx));
    })
    .expect("the window is open");
}

pub(super) fn at_work(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    cx.update(|cx| workspace.read(cx).panes[&91].view.read(cx).lenses_at_work())
}

pub(super) fn open(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>, Entity<Terminal>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91], "main", window, cx);
        ws
    });
    let terminal = cx.update(|cx| workspace.read(cx).panes[&91].terminal.clone());
    (guard, handle, workspace, terminal)
}

#[gpui_kit::test]
fn the_palette_lists_the_tree_and_the_table_only_while_the_pane_has_a_block_that_has_them(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal) = open(cx);
    assert!(!listed(cx, handle, &workspace, Command::TreeLens), "a pane that has printed nothing has no tree");
    assert!(!listed(cx, handle, &workspace, Command::ListingLens), "and no table");

    cx.update(|cx| print(&terminal, "cargo tree", TREE, 9_920_001, cx));
    assert!(listed(cx, handle, &workspace, Command::TreeLens), "a block of `cargo tree` has the tree");
    assert!(!listed(cx, handle, &workspace, Command::ListingLens), "and not the table");

    cx.update(|cx| print(&terminal, "ls -l", LISTING, 9_920_101, cx));
    assert!(listed(cx, handle, &workspace, Command::TreeLens), "the block before it still has it");
    assert!(listed(cx, handle, &workspace, Command::ListingLens), "and `ls -l` has the table");

    let entries = cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open");
    let title = |command: Command| entries.iter().find(|entry| matches!(entry.choice, Choice::Command(found) if found == command)).map(|entry| entry.title.clone());
    assert_eq!(title(Command::TreeLens).as_deref(), Some("Show output as tree"), "in the words of the other commands");
    assert_eq!(title(Command::ListingLens).as_deref(), Some("Show output as table"));
}

#[gpui_kit::test]
fn a_block_that_prints_the_same_text_under_another_command_has_no_tree_in_the_palette(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal) = open(cx);
    cx.update(|cx| print(&terminal, "cat tree.txt", TREE, 9_921_001, cx));
    assert!(!listed(cx, handle, &workspace, Command::TreeLens), "it is the command that says it may be a tree, not how its text looks");
    cx.update(|cx| print(&terminal, "cat list.txt", LISTING, 9_921_101, cx));
    assert!(!listed(cx, handle, &workspace, Command::ListingLens));
}

#[gpui_kit::test]
fn the_tree_command_puts_the_tree_to_work_on_the_last_block_that_has_it_and_the_same_command_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal) = open(cx);
    cx.update(|cx| print(&terminal, "cargo tree", TREE, 9_922_001, cx));
    cx.update(|cx| print(&terminal, "echo done", "done\n", 9_922_101, cx));
    assert_eq!(at_work(cx, &workspace), 0);
    ask(cx, handle, &workspace, Command::TreeLens);
    assert_eq!(corner(cx, &workspace), None, "it had a tree to show, so it says nothing");
    assert_eq!(at_work(cx, &workspace), 1, "the tree is at work on the block before the last one");
    ask(cx, handle, &workspace, Command::TreeLens);
    assert_eq!(at_work(cx, &workspace), 0, "the same command puts the text back");
    assert_eq!(corner(cx, &workspace), None);
}

#[gpui_kit::test]
fn the_table_command_puts_the_table_to_work(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal) = open(cx);
    cx.update(|cx| print(&terminal, "ls -l", LISTING, 9_923_001, cx));
    ask(cx, handle, &workspace, Command::ListingLens);
    assert_eq!(corner(cx, &workspace), None);
    assert_eq!(at_work(cx, &workspace), 1);
    ask(cx, handle, &workspace, Command::ListingLens);
    assert_eq!(at_work(cx, &workspace), 0);
}

#[gpui_kit::test]
fn a_pane_with_no_such_block_says_so_quietly_and_a_block_of_no_known_shape_says_so_too(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal) = open(cx);
    // Run from a key or by name, with no block that has the lens: a note and not a trouble, and nothing is at work.
    ask(cx, handle, &workspace, Command::TreeLens);
    assert_eq!(corner(cx, &workspace), Some(("No tree here".to_string(), false)));
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&91).expect("the pane").note = None));
    ask(cx, handle, &workspace, Command::ListingLens);
    assert_eq!(corner(cx, &workspace), Some(("No listing here".to_string(), false)));
    assert_eq!(at_work(cx, &workspace), 0);

    // A block of `cargo tree` that failed: the command line says it may be a tree, the text says it is none, and the pane says that.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&91).expect("the pane").note = None));
    cx.update(|cx| print(&terminal, "cargo tree", "error: could not find `Cargo.toml` in `/tmp` or any parent directory\n", 9_924_001, cx));
    ask(cx, handle, &workspace, Command::TreeLens);
    assert_eq!(corner(cx, &workspace), Some(("not a tree I know".to_string(), false)));
    assert_eq!(at_work(cx, &workspace), 0, "and it shows nothing");

    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&91).expect("the pane").note = None));
    cx.update(|cx| print(&terminal, "ls -l", "ls: nope: No such file or directory\n", 9_924_101, cx));
    ask(cx, handle, &workspace, Command::ListingLens);
    assert_eq!(corner(cx, &workspace), Some(("not a listing I know".to_string(), false)));
    assert_eq!(at_work(cx, &workspace), 0);
}
