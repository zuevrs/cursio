//! Control-G at the window's end (`draft_edit.rs`): the draft is put in a file in the Thread's folder, the editor is run on it in a tab of its own, and when that program ends the words that it left in the
//! file go back to the Thread, the file goes and the tab goes. The shell that names the editor is not asked and no editor is started: the tab is a stand-in pane of GPUI's test platform whose session is closed,
//! and what the editor does is done by hand to the file and told to the pane as its program's end.

use super::agent_update_in_place_tests::{open_agents, tabs_of};
use super::agent_update_thread_tests::{a_thread, notes};
use super::agent_update_window_tests::{Scene, the_tab};
use super::*;
use gpui_kit::TestAppContext;

/// The Thread of pane 1 of the scene works in a folder of this test's own, and the folder is given back.
pub(super) fn in_a_folder(cx: &mut TestAppContext, scene: &Scene, name: &str) -> PathBuf {
    let folder = crate::testkit::scratch::fresh(name);
    let terminal = scene.2.read_with(cx, |ws, _| ws.panes[&1].terminal.clone());
    let given = folder.clone();
    terminal.update(cx, |terminal, _| terminal.cwd = Some(given));
    folder
}

/// The words in the field of the Thread of pane 1.
pub(super) fn field(cx: &mut TestAppContext, scene: &Scene) -> String {
    scene.2.read_with(cx, |ws, cx| ws.panes[&1].chat.as_ref().expect("a Thread").read(cx).draft(cx))
}

/// The field is given words, as typing leaves them.
pub(super) fn write(cx: &mut TestAppContext, scene: &Scene, text: &str) {
    let ws = scene.2.clone();
    cx.update_window(scene.1, |_, window, cx| {
        let chat = ws.read(cx).panes[&1].chat.clone().expect("a Thread");
        chat.update(cx, |chat, cx| chat.composer.update(cx, |input, cx| input.set_value(text, window, cx)));
    })
    .unwrap();
    cx.run_until_parked();
}

/// Control-G has been pressed in the Thread of pane 1 and the shell has said that `editor` is the person's: what `draft_edit_start` and `draft_edit_begin` do between them. Whether it began.
pub(super) fn hand_off(cx: &mut TestAppContext, scene: &Scene, editor: Option<&str>) -> bool {
    let words = field(cx, scene);
    let ws = scene.2.clone();
    let began = scene
        .1
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                let waits = ws.draft_edit_wait(1, words, window, cx);
                if waits {
                    ws.draft_edit_begin(1, editor.map(str::to_string), window, cx);
                }
                waits
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    began
}

/// What is in the folder now.
pub(super) fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir).map(|entries| entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect()).unwrap_or_default();
    found.sort();
    found
}

/// The program's end, told to the pane: what the pane's own subscription in the window hears.
pub(super) fn ends(cx: &mut TestAppContext, terminal: &Entity<Terminal>, code: i32) {
    terminal.update(cx, |_, cx| cx.emit(TerminalEvent::Exited(code)));
    cx.run_until_parked();
}

fn active(cx: &mut TestAppContext, scene: &Scene) -> Option<PaneId> {
    scene.2.read_with(cx, |ws, _| ws.active_pane_of_test())
}

#[gpui_kit::test]
fn an_editor_that_ends_well_gives_its_words_to_the_thread_and_the_file_and_the_tab_go(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "editor-ok", &[]);
    a_thread(cx, &scene, 1, "Claude Code");
    let folder = in_a_folder(cx, &scene, "draft-editor-ok");
    write(cx, &scene, "first words");
    let tabs = tabs_of(cx, &scene);
    assert!(hand_off(cx, &scene, Some("stand-in-editor --wait")));
    // The editor has a tab of its own, which runs a program on a file in the Thread's folder that holds the draft.
    assert_eq!(tabs_of(cx, &scene), tabs + 1);
    let (tab, terminal) = the_tab(cx, &scene);
    assert_ne!(tab, 1);
    let program = terminal.read_with(cx, |terminal, _| terminal.program.clone()).expect("the tab runs a program in the place of the login shell");
    let files = files_in(&folder);
    let [file] = &files[..] else { panic!("one file for the draft, in the Thread's folder: {files:?}") };
    assert_eq!(std::fs::read_to_string(file).unwrap(), "first words\n");
    let line = program.last().unwrap().trim_end();
    assert!(line.contains(" stand-in-editor --wait ") && line.ends_with(&crate::agents::quoted(&file.to_string_lossy())), "the editor as the shell named it, and the file as one word: {program:?}");
    assert_eq!(field(cx, &scene), "first words", "the field has its words while the editor has them");
    // The editor writes and ends.
    std::fs::write(file, "edited words\nover two lines\n").unwrap();
    ends(cx, &terminal, 0);
    assert_eq!(field(cx, &scene), "edited words\nover two lines", "what the editor left is in the field");
    assert!(files_in(&folder).is_empty(), "the file is gone");
    assert_eq!(tabs_of(cx, &scene), tabs, "and so is the tab of the editor");
    assert_eq!(active(cx, &scene), Some(1), "the keyboard is the Thread's again");
    assert!(scene.2.read_with(cx, |ws, _| ws.draft_edits.is_empty()), "nothing is left of the hand-off");
}

#[gpui_kit::test]
fn an_editor_that_ends_with_an_error_leaves_the_field_as_it_was_says_so_once_and_takes_the_file_away(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "editor-error", &[]);
    a_thread(cx, &scene, 1, "Claude Code");
    let folder = in_a_folder(cx, &scene, "draft-editor-error");
    write(cx, &scene, "kept words");
    let before = notes(cx, &scene, 1).len();
    assert!(hand_off(cx, &scene, Some("stand-in-editor")));
    let (_, terminal) = the_tab(cx, &scene);
    let files = files_in(&folder);
    std::fs::write(&files[0], "words that were never meant\n").unwrap();
    ends(cx, &terminal, 1);
    assert_eq!(field(cx, &scene), "kept words", "an editor that ended with an error is a draft that is not taken");
    assert_eq!(notes(cx, &scene, 1).len(), before + 1, "and the Thread says so, once");
    assert!(files_in(&folder).is_empty());
    assert!(scene.2.read_with(cx, |ws, _| ws.draft_edits.is_empty()));
}

#[gpui_kit::test]
fn no_editor_named_is_one_quiet_line_and_no_file_and_no_tab(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "editor-none", &[]);
    a_thread(cx, &scene, 1, "Claude Code");
    let folder = in_a_folder(cx, &scene, "draft-editor-none");
    write(cx, &scene, "words");
    let (tabs, before) = (tabs_of(cx, &scene), notes(cx, &scene, 1).len());
    assert!(hand_off(cx, &scene, None));
    assert_eq!(notes(cx, &scene, 1).len(), before + 1, "one quiet line");
    assert_eq!(tabs_of(cx, &scene), tabs, "no tab opened");
    assert!(files_in(&folder).is_empty(), "nothing was written");
    assert!(scene.2.read_with(cx, |ws, _| ws.draft_edits.is_empty()));
    assert_eq!(field(cx, &scene), "words");
}

#[gpui_kit::test]
fn a_second_control_g_while_the_editor_is_open_begins_no_second_one_and_goes_to_its_tab(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "editor-twice", &[]);
    a_thread(cx, &scene, 1, "Claude Code");
    let folder = in_a_folder(cx, &scene, "draft-editor-twice");
    write(cx, &scene, "words");
    assert!(hand_off(cx, &scene, Some("stand-in-editor")));
    let (tab, terminal) = the_tab(cx, &scene);
    let tabs = tabs_of(cx, &scene);
    // The person is back in the Thread's tab and presses the key again.
    let ws = scene.2.clone();
    let _ = scene.1.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.go_to_pane(1, window, cx))).unwrap();
    assert_eq!(active(cx, &scene), Some(1));
    assert!(!hand_off(cx, &scene, Some("stand-in-editor")), "the hand-off that is open is the one");
    assert_eq!(active(cx, &scene), Some(tab), "the person is taken to the editor");
    assert_eq!((tabs_of(cx, &scene), files_in(&folder).len()), (tabs, 1), "no second tab and no second file");
    ends(cx, &terminal, 0);
    assert!(files_in(&folder).is_empty());
}

#[gpui_kit::test]
fn a_tab_of_the_editor_that_is_closed_takes_the_file_away_and_leaves_the_thread_as_it_was(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "editor-closed", &[]);
    a_thread(cx, &scene, 1, "Claude Code");
    let folder = in_a_folder(cx, &scene, "draft-editor-closed");
    write(cx, &scene, "words");
    let before = notes(cx, &scene, 1).len();
    assert!(hand_off(cx, &scene, Some("stand-in-editor")));
    let (tab, _) = the_tab(cx, &scene);
    let ws = scene.2.clone();
    scene.1.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.close_pane_by_id(tab, window, cx))).unwrap();
    cx.run_until_parked();
    assert!(files_in(&folder).is_empty(), "the file goes with the tab");
    assert!(scene.2.read_with(cx, |ws, _| ws.draft_edits.is_empty()));
    assert_eq!(field(cx, &scene), "words");
    assert_eq!(notes(cx, &scene, 1).len(), before, "a tab that the person closed is no error of the editor's");
}

#[gpui_kit::test]
fn a_thread_that_is_closed_while_its_editor_is_open_leaves_the_editor_its_file_until_it_ends(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "editor-thread-gone", &[]);
    a_thread(cx, &scene, 1, "Claude Code");
    let folder = in_a_folder(cx, &scene, "draft-editor-thread-gone");
    write(cx, &scene, "words");
    assert!(hand_off(cx, &scene, Some("stand-in-editor")));
    let (tab, terminal) = the_tab(cx, &scene);
    let ws = scene.2.clone();
    scene.1.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.close_pane_by_id(1, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(files_in(&folder).len(), 1, "the editor still has the file");
    ends(cx, &terminal, 0);
    assert!(files_in(&folder).is_empty(), "and it goes when the editor ends");
    assert!(scene.2.read_with(cx, |ws, _| !ws.panes.contains_key(&tab) && ws.draft_edits.is_empty()));
}
