//! `Insert recent path...` in a window (`build186`, l2): the command opens a list of the folders of the panes and the paths of the last commands, and the
//! row that is picked is typed whole and quoted into the pane that has the keyboard. GPUI's test platform: the panes are stand-ins whose sessions are
//! closed (what a pane was asked to send is read from its `Terminal`), the record of commands is the window's own, in memory (`history::own_log` keeps a
//! test off the disk), and the folders and the file are made in a folder of the test's own. No shell, no agent and no pty is used.

use super::float_window_tests::{Scene, open, run, settle};
use super::recent_path_list::{NOTHING, paths_not_here};
use super::*;
use crate::config::KeysConfig;
use crate::testkit::scratch::Scratch;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The chord of the tests: no command of the window has it, and the tests give it to `Insert recent path...` in place of its own Control-Command-I.
const CHORD: &str = "alt-cmd-j";

/// The name of the file the tests list: Cyrillic, so that a name that is not ASCII is shown to stay whole.
fn note_name() -> String {
    "\u{417}\u{430}\u{43c}\u{435}\u{442}\u{43a}\u{438}.md".to_string()
}

/// What the tests list: `work app` (a folder with a blank in its name) that holds the note, and `plain`, a folder.
pub(super) struct Place {
    _scratch: Scratch,
    pub(super) work: PathBuf,
    pub(super) note: PathBuf,
    pub(super) plain: PathBuf,
}

pub(super) fn place(name: &str) -> Place {
    let scratch = Scratch::new(name);
    let root = crate::os_fs::canonical(scratch.create()).expect("the folder is there");
    let (work, plain) = (root.join("work app"), root.join("plain"));
    std::fs::create_dir_all(&work).expect("a folder");
    std::fs::create_dir_all(&plain).expect("a folder");
    let note = work.join(note_name());
    std::fs::write(&note, "a note").expect("a file");
    Place { _scratch: scratch, work, note, plain }
}

/// What a name is typed as where no quotes are needed for it and where they are (the rule is `view::shell_quote`, pinned on its own).
pub(super) fn quoted(path: &Path) -> String {
    crate::view::shell_quote(&path.to_string_lossy()).expect("a name with no control character")
}

/// The pane `id` says it is in `folder` (what a shell tells by `OSC 7`), or in none.
pub(super) fn set_folder(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, folder: Option<PathBuf>) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&id].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = folder));
}

/// A window of the tab `[1, 2]` with the app's keys, the keyboard in pane 1, and no folder in either pane (the stand-in panes start in `/tmp/project`, which
/// may be there on the machine that runs the test).
pub(super) fn fresh(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, workspace) = open(cx, &[&[1, 2]]);
    for id in [1, 2] {
        set_folder(cx, &workspace, id, None);
    }
    give_the_keyboard(cx, handle, &workspace, 1);
    (guard, handle, workspace)
}

/// The same with the chord given to the command.
fn window_with_the_key(cx: &mut TestAppContext) -> Scene {
    let scene = fresh(cx);
    let keys = KeysConfig { rows: [("insert-recent-path".to_string(), vec![CHORD.to_string()])].into_iter().collect(), ..KeysConfig::default() };
    cx.update(|cx| crate::app::bind_keys_with(cx, &keys));
    scene
}

pub(super) fn give_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    run(cx, handle, workspace, move |ws, window, cx| ws.focus_pane(id, window, cx));
}

/// Pane 1 is in `work app`, and two commands ran in `plain`: one that named the note, one that named a file that is not there.
pub(super) fn teach(cx: &mut TestAppContext, workspace: &Entity<Workspace>, place: &Place) {
    set_folder(cx, workspace, 1, Some(place.work.clone()));
    let log = cx.update(|cx| workspace.read(cx).history.own());
    let ran_in = place.plain.to_string_lossy().into_owned();
    assert!(log.note(1_000, &ran_in, &format!("cat '{}'", place.note.display()), Some(0)), "the first command is kept");
    assert!(log.note(2_000, &ran_in, "cat /no/such/place/gone.txt", Some(1)), "the second command is kept");
}

/// What the pane `id` was asked to send since the window opened.
pub(super) fn sent_to(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<Vec<u8>> {
    cx.update(|cx| workspace.read(cx).panes[&id].terminal.read(cx).written_bytes())
}

/// The rows of the list that is open, by their titles, the first row first.
pub(super) fn titles(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    let told = said(cx, workspace);
    assert!(!told.is_empty(), "a list is open");
    // A line of the description is two blanks, `>` for the row the keys are on or a blank, a blank, and the title.
    told.lines().skip(1).map(|line| line.get(4..).unwrap_or_default().to_string()).collect()
}

pub(super) fn said(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).palette.clone().map(|palette| palette.read(cx).describe(cx)).unwrap_or_default())
}

pub(super) fn palette_is_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).palette.is_some())
}

pub(super) fn the_keyboard_is_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) -> bool {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).panes[&id].focus_handle(cx).is_focused(window)).expect("the window is open")
}

pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_key_opens_the_folders_of_the_panes_first_and_then_the_paths_of_the_last_commands_that_are_still_there(cx: &mut TestAppContext) {
    let place = place("recent-paths-list");
    let (_guard, handle, workspace) = window_with_the_key(cx);
    teach(cx, &workspace, &place);
    press(cx, handle, CHORD);
    assert_eq!(
        titles(cx, &workspace),
        ["work app/".to_string(), "plain/".to_string(), note_name()],
        "the folder of the pane, then the last command's folder (its file was not there, and is not listed), then the file that the first one named"
    );
    assert!(said(cx, &workspace).contains("> work app/"), "the first row is the one the keys are on: {}", said(cx, &workspace));
}

#[gpui_kit::test]
fn return_types_the_path_whole_and_quoted_into_the_pane_that_had_the_keyboard_and_sends_nothing(cx: &mut TestAppContext) {
    let place = place("recent-paths-return");
    let (_guard, handle, workspace) = window_with_the_key(cx);
    teach(cx, &workspace, &place);
    press(cx, handle, CHORD);
    press(cx, handle, "enter");
    assert_eq!(sent_to(cx, &workspace, 1), [format!("{} ", quoted(&place.work)).into_bytes()], "the whole path, in quotes for its blank, and a space after it for what comes next");
    assert!(sent_to(cx, &workspace, 2).is_empty(), "the other pane was sent nothing");
    assert!(!palette_is_open(cx, &workspace), "the list is put away by the pick");
    assert!(the_keyboard_is_in(cx, handle, &workspace, 1), "and the keyboard is back in the pane");
}

#[gpui_kit::test]
fn a_file_with_a_cyrillic_name_in_a_folder_with_a_blank_is_typed_as_one_word(cx: &mut TestAppContext) {
    let place = place("recent-paths-whole");
    let (_guard, handle, workspace) = window_with_the_key(cx);
    teach(cx, &workspace, &place);
    press(cx, handle, CHORD);
    press(cx, handle, "down");
    press(cx, handle, "down");
    press(cx, handle, "enter");
    assert_eq!(sent_to(cx, &workspace, 1), [format!("{} ", quoted(&place.note)).into_bytes()], "one quoted word: the blank and the letters are kept as they are");
}

#[gpui_kit::test]
fn escape_puts_the_list_away_and_types_nothing(cx: &mut TestAppContext) {
    let place = place("recent-paths-escape");
    let (_guard, handle, workspace) = window_with_the_key(cx);
    teach(cx, &workspace, &place);
    press(cx, handle, CHORD);
    assert!(palette_is_open(cx, &workspace));
    press(cx, handle, "escape");
    assert!(!palette_is_open(cx, &workspace));
    assert!(sent_to(cx, &workspace, 1).is_empty() && sent_to(cx, &workspace, 2).is_empty(), "nothing was typed anywhere");
    assert!(the_keyboard_is_in(cx, handle, &workspace, 1));
}

#[gpui_kit::test]
fn the_pane_that_has_the_keyboard_is_the_first_and_the_path_goes_to_it(cx: &mut TestAppContext) {
    let place = place("recent-paths-focus");
    let (_guard, handle, workspace) = window_with_the_key(cx);
    teach(cx, &workspace, &place);
    set_folder(cx, &workspace, 2, Some(place.plain.clone()));
    give_the_keyboard(cx, handle, &workspace, 2);
    press(cx, handle, CHORD);
    assert_eq!(titles(cx, &workspace)[..2], ["plain/".to_string(), "work app/".to_string()], "the folder of the pane with the keyboard leads, the other pane's follows");
    press(cx, handle, "enter");
    assert_eq!(sent_to(cx, &workspace, 2), [format!("{} ", quoted(&place.plain)).into_bytes()], "typed into pane 2");
    assert!(sent_to(cx, &workspace, 1).is_empty());
}

#[gpui_kit::test]
fn a_window_that_has_no_recent_path_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_with_the_key(cx);
    press(cx, handle, CHORD);
    let told = said(cx, &workspace);
    assert!(told.contains("0 results") && told.contains(NOTHING), "{told}");
    press(cx, handle, "enter");
    assert!(sent_to(cx, &workspace, 1).is_empty(), "there is no row to pick");
}

#[gpui_kit::test]
fn with_no_key_given_the_chord_does_nothing_and_the_palette_has_the_command_by_its_name(cx: &mut TestAppContext) {
    let place = place("recent-paths-by-name");
    let (_guard, handle, workspace) = fresh(cx);
    teach(cx, &workspace, &place);
    press(cx, handle, CHORD);
    assert!(!palette_is_open(cx, &workspace), "the command has no key of its own");
    // What an unbound chord may have said to the pane is not the command's: the pick is read from what comes after it.
    let before = sent_to(cx, &workspace, 1).len();
    press(cx, handle, "cmd-shift-p");
    let typed: Vec<String> = "insert recent path".chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect();
    press(cx, handle, &typed.join(" "));
    press(cx, handle, "enter");
    assert_eq!(titles(cx, &workspace).first().map(String::as_str), Some("work app/"), "the command opened the list: {}", said(cx, &workspace));
    press(cx, handle, "enter");
    assert_eq!(sent_to(cx, &workspace, 1)[before..], [format!("{} ", quoted(&place.work)).into_bytes()]);
}

#[gpui_kit::test]
fn a_window_of_another_computer_lists_none_of_this_macs_paths(cx: &mut TestAppContext) {
    let place = place("recent-paths-computer");
    let (_guard, handle, workspace) = window_with_the_key(cx);
    teach(cx, &workspace, &place);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("box".to_string())));
    press(cx, handle, CHORD);
    let told = said(cx, &workspace);
    assert!(told.contains("0 results") && told.contains(&paths_not_here()), "{told}");
}

#[gpui_kit::test]
fn with_the_switch_off_the_list_is_the_folders_of_the_panes_alone_and_on_again_it_has_the_paths_of_the_commands(cx: &mut TestAppContext) {
    let place = place("recent-paths-switch");
    let (_guard, handle, workspace) = window_with_the_key(cx);
    teach(cx, &workspace, &place);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.terminal.recent_paths = false));
    press(cx, handle, CHORD);
    assert_eq!(titles(cx, &workspace), ["work app/".to_string()], "the folder the pane is in; what the commands named (a folder and a file) is not read");
    press(cx, handle, "escape");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.terminal.recent_paths = true));
    press(cx, handle, CHORD);
    assert_eq!(titles(cx, &workspace), ["work app/".to_string(), "plain/".to_string(), note_name()], "on again, the paths of the commands follow the folder of the pane");
}
