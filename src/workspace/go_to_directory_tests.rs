//! `Go to folder...` (b3545): Rex Beta's Shift-Command-G, when no find is open, lists the folders that a shell may go to, and the one that is picked is gone to by a
//! `cd` that the shell is given and runs. Here the key is the one that Find previous has, and it is the list's only while a shell is at its prompt in the pane and no find
//! bar is open in it: where a find is open the key steps through it as it did, and a pane that has a program in it (an agent, an editor) is never given a line to run.
//! GPUI's test platform: the panes are stand-ins whose sessions are closed (what a pane was asked to send is read from its `Terminal`), the record of commands is the
//! window's own, in memory, and the folders are made in a folder of the test's own. No shell, no agent and no pty is used.

use super::float_window_tests::{Scene, open, run, settle};
use super::*;
use crate::testkit::scratch::Scratch;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What the tests list: `work app` (a folder with a blank in its name) that holds the note, and `plain`, a folder.
struct Place {
    _scratch: Scratch,
    work: PathBuf,
    note: PathBuf,
    plain: PathBuf,
}

fn place(name: &str) -> Place {
    let scratch = Scratch::new(name);
    let root = crate::os_fs::canonical(scratch.create()).expect("the folder is there");
    let (work, plain) = (root.join("work app"), root.join("plain"));
    std::fs::create_dir_all(&work).expect("a folder");
    std::fs::create_dir_all(&plain).expect("a folder");
    let note = work.join("note.md");
    std::fs::write(&note, "a note").expect("a file");
    Place { _scratch: scratch, work, note, plain }
}

/// The pane `id` says it is in `folder` (what a shell tells by `OSC 7`), or in none.
fn set_folder(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, folder: Option<PathBuf>) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&id].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = folder));
}

/// The pane `id` has a program in it, as an agent is (what its shell is not).
fn run_program_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, program: &str) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&id].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.process = Some(program.to_string())));
}

/// A window of the tab `[1, 2]` with the app's keys, the keyboard in pane 1, and no folder in either pane (the stand-in panes start in `/tmp/project`, which may be
/// there on the machine that runs the test).
fn fresh(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, workspace) = open(cx, &[&[1, 2]]);
    for id in [1, 2] {
        set_folder(cx, &workspace, id, None);
    }
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(1, window, cx));
    (guard, handle, workspace)
}

/// Pane 1 is in `work app`, and two commands ran in `plain`: one that named the note, one that named a file that is not there.
fn teach(cx: &mut TestAppContext, workspace: &Entity<Workspace>, place: &Place) {
    set_folder(cx, workspace, 1, Some(place.work.clone()));
    let log = cx.update(|cx| workspace.read(cx).history.own());
    let ran_in = place.plain.to_string_lossy().into_owned();
    assert!(log.note(1_000, &ran_in, &format!("cat '{}'", place.note.display()), Some(0)), "the first command is kept");
    assert!(log.note(2_000, &ran_in, "cat /no/such/place/gone.txt", Some(1)), "the second command is kept");
}

/// What the pane `id` was asked to send since the window opened, as one line of bytes.
fn sent_to(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<u8> {
    cx.update(|cx| workspace.read(cx).panes[&id].terminal.read(cx).written_bytes()).concat()
}

/// The rows of the list that is open, by their titles, the first row first.
fn titles(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    let told = said(cx, workspace);
    assert!(!told.is_empty(), "a list is open");
    // A line of the description is two blanks, `>` for the row the keys are on or a blank, a blank, and the title.
    told.lines().skip(1).map(|line| line.get(4..).unwrap_or_default().to_string()).collect()
}

fn said(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).palette.clone().map(|palette| palette.read(cx).describe(cx)).unwrap_or_default())
}

fn palette_is_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).palette.is_some())
}

/// Whether the find bar of pane `id` is open.
fn find_is_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&id].view.read(cx).find.is_some())
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

#[gpui_kit::test]
fn shift_command_g_with_no_find_open_at_a_prompt_lists_the_folders_to_go_to_and_none_of_the_files(cx: &mut TestAppContext) {
    let place = place("go-to-folder-list");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    press(cx, handle, "cmd-shift-g");
    assert!(palette_is_open(cx, &workspace), "the key lists the folders where no find is open");
    assert!(!find_is_open(cx, &workspace, 1), "and does not open the find bar in its place");
    let rows = titles(cx, &workspace);
    assert!(
        rows.len() == 1 && rows[0].starts_with("plain"),
        "the folder of the last command and no other row: not the one that the pane is in already, and not the file that the first command named: {rows:?}"
    );
}

/// The pane `id` was asked to run `words` in place of the login shell (a shell of the menu of a new tab, `terminal_command`).
fn run_in_place_of_the_shell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, words: &[&str]) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&id].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.program = Some(words.iter().map(|word| word.to_string()).collect())));
}

#[gpui_kit::test]
fn the_folder_that_is_picked_is_gone_to_by_a_cd_that_the_pane_is_given_and_runs(cx: &mut TestAppContext) {
    let place = place("go-to-folder-pick");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    press(cx, handle, "cmd-shift-g");
    press(cx, handle, "enter");
    // The line that takes a shell into the folder is of the shell's own kind (`os_shell::typed_form`): `cd` and the name quoted for a Unix shell, `Set-Location -LiteralPath` for the PowerShell that a pane has on Windows.
    let line = if cfg!(windows) {
        super::go_to_directory::cd_command(&place.plain, None).expect("a name with no control character")
    } else {
        format!("cd {}", crate::view::shell_quote(&place.plain.to_string_lossy()).expect("a name with no control character"))
    };
    assert_eq!(sent_to(cx, &workspace, 1), format!("\u{15}{line}\r").into_bytes(), "the line is cleared, the line that goes into the folder is typed whole and quoted, and it is run");
    assert!(sent_to(cx, &workspace, 2).is_empty(), "the other pane was sent nothing");
    assert!(!palette_is_open(cx, &workspace), "the list is put away by the pick");
}

#[gpui_kit::test]
fn with_a_find_open_the_key_steps_through_it_as_it_did_and_lists_nothing(cx: &mut TestAppContext) {
    let place = place("go-to-folder-find");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    press(cx, handle, "cmd-f");
    assert!(find_is_open(cx, &workspace, 1), "the find bar is open");
    press(cx, handle, "cmd-shift-g");
    assert!(!palette_is_open(cx, &workspace), "a find that is open keeps the key");
    assert!(find_is_open(cx, &workspace, 1));
}

#[gpui_kit::test]
fn a_pane_that_has_a_program_in_it_is_given_no_line_and_the_key_does_what_it_did(cx: &mut TestAppContext) {
    let place = place("go-to-folder-program");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    run_program_in(cx, &workspace, 1, "claude");
    press(cx, handle, "cmd-shift-g");
    assert!(!palette_is_open(cx, &workspace), "no list for a pane that is not at a prompt");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "nothing was typed into the program");
}

#[gpui_kit::test]
fn the_palette_has_go_to_folder_while_a_shell_is_at_its_prompt_and_not_while_a_program_is_in_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = fresh(cx);
    let listed = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).palette_entries(cx).into_iter().any(|entry| entry.choice == Choice::Command(Command::GoToDirectory)));
    assert!(listed(cx), "a shell at its prompt may be given a cd");
    run_program_in(cx, &workspace, 1, "claude");
    run(cx, handle, &workspace, |_, _, _| {});
    assert!(!listed(cx), "an agent in the pane is not given a line to run");
}

#[gpui_kit::test]
fn the_folder_that_is_picked_is_gone_to_in_the_words_of_the_shell_that_the_pane_runs(cx: &mut TestAppContext) {
    let place = place("go-to-folder-program");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    // The pane was asked to run PowerShell, so the line is the one that PowerShell reads, whichever shell a new pane starts with (on a Unix, a POSIX one).
    run_in_place_of_the_shell(cx, &workspace, 1, &["pwsh", "-NoLogo"]);
    press(cx, handle, "cmd-shift-g");
    press(cx, handle, "enter");
    let sent = String::from_utf8(sent_to(cx, &workspace, 1)).expect("text");
    let folder = place.plain.to_string_lossy().into_owned();
    assert!(sent.starts_with("\u{15}Set-Location -LiteralPath ") && sent.contains(&folder) && sent.ends_with('\r'), "the line is PowerShell's `Set-Location`: {sent:?}");
}
