//! The hand-off of a draft to the person's editor, written down while the editor is open and let go of when it ends (`draft_edit.rs`, `draft_editor::left`): a window that ends with the editor open leaves
//! the record behind, for the Thread of the next window to take its words back from (what that does is tried in `draft_editor::left`, with no window).

use super::agent_update_in_place_tests::open_agents;
use super::agent_update_thread_tests::a_thread;
use super::agent_update_window_tests::the_tab;
use super::draft_edit_tests::{ends, files_in, hand_off, in_a_folder, write};
use super::*;
use crate::draft_editor::left::Handoff;
use crate::testkit::scrollsave::use_test_draft_dir;
use gpui_kit::TestAppContext;

fn records(state: &Path) -> Vec<PathBuf> {
    files_in(&state.join("editor-handoffs"))
}

#[gpui_kit::test]
fn the_hand_off_is_written_down_while_the_editor_is_open_and_is_gone_when_it_ends(cx: &mut TestAppContext) {
    let drafts = use_test_draft_dir("editor-record");
    let scene = open_agents(cx, "editor-record", &[]);
    a_thread(cx, &scene, 1, "Claude Code");
    let folder = in_a_folder(cx, &scene, "draft-editor-record");
    write(cx, &scene, "first words");
    assert!(hand_off(cx, &scene, Some("stand-in-editor --wait")));
    let files = files_in(&folder);
    let [record] = &records(drafts.path())[..] else { panic!("one record for the one hand-off") };
    let handoff: Handoff = serde_json::from_slice(&std::fs::read(record).unwrap()).expect("a record that reads back");
    assert_eq!(handoff.file, files[0], "the file that the editor was given");
    assert_eq!(handoff.was, "first words", "the words that it was made from");
    assert_eq!(handoff.window, std::process::id(), "and the window that made it");
    assert!(!handoff.keys.is_empty() && handoff.keys.iter().all(|key| key.starts_with("chat-session:")), "the Thread is named by its session: {:?}", handoff.keys);
    // The editor ends well: the hand-off is over, and there is nothing for another window to take.
    let (_, terminal) = the_tab(cx, &scene);
    ends(cx, &terminal, 0);
    assert!(records(drafts.path()).is_empty(), "no record of a hand-off that is over");
    assert!(files_in(&folder).is_empty());
}

#[gpui_kit::test]
fn the_hand_off_of_an_editor_that_is_closed_is_not_kept_either(cx: &mut TestAppContext) {
    let drafts = use_test_draft_dir("editor-record-closed");
    let scene = open_agents(cx, "editor-record-closed", &[]);
    a_thread(cx, &scene, 1, "Claude Code");
    in_a_folder(cx, &scene, "draft-editor-record-closed");
    write(cx, &scene, "kept words");
    assert!(hand_off(cx, &scene, Some("stand-in-editor")));
    assert_eq!(records(drafts.path()).len(), 1);
    let (_, terminal) = the_tab(cx, &scene);
    ends(cx, &terminal, 1);
    assert!(records(drafts.path()).is_empty(), "an editor that ended with an error leaves no record");
}
