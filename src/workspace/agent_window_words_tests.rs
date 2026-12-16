//! What was typed in the Changes panel of the window of an agent, and no pause in the typing has written yet, when that window goes. The pause is a task of the workspace of the window, which is let go of
//! with it, so the window writes the words itself before it goes: by its red button and the key that closes it (the agent goes back to the window it came from), and when the program of the agent ends and
//! there is nothing left to show. The windows are stand-ins over a session of the test that keeps no pane; nothing is spawned.

use super::agent_window_move_tests::{move_it, press_the_red_button, seat_of, three_tabs};
use super::agent_window_tests::draw;
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The panel of the window of the agent shows the Changes of the project in `root`, and the box for the message of a commit holds `words` as a keystroke leaves them: nothing is written until the
/// pause in the typing is over. The file that the words are to be written to is returned.
fn type_message(cx: &mut TestAppContext, window: AnyWindowHandle, agent: &Entity<Workspace>, root: &Path, words: &str) -> PathBuf {
    cx.update_window(window, |_, window, cx| agent.update(cx, |ws, cx| ws.changes_words_for_test(root.to_path_buf(), words, window, cx))).expect("the window is open");
    agent.read_with(cx, |ws, _| ws.commit_file_for_test(root)).expect("the folder of drafts is the test's own")
}

fn read(file: &Path) -> Option<String> {
    std::fs::read_to_string(file).ok()
}

#[gpui_kit::test]
fn the_red_button_of_the_window_of_an_agent_writes_the_message_typed_in_its_changes_panel(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("agent-window-changes-red");
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    draw(cx, agent_handle);
    let file = type_message(cx, agent_handle, &agent, Path::new("/w-agent-window/project"), "Fix the first line");
    assert!(!file.exists(), "the pause in the typing is not over: nothing is written while it runs");

    press_the_red_button(cx, agent_handle);
    assert!(agent_handle.update(cx, |_, _, _| ()).is_err(), "the window is gone");
    assert_eq!(read(&file).as_deref(), Some("Fix the first line"), "the window wrote the words before it went");
}

#[gpui_kit::test]
fn the_window_of_an_agent_whose_program_ended_writes_the_message_typed_in_its_changes_panel(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("agent-window-changes-ended");
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    draw(cx, agent_handle);
    let file = type_message(cx, agent_handle, &agent, Path::new("/w-agent-window/ended"), "Words of the last moment");
    assert!(!file.exists());

    // The pane was closed from somewhere else (the command line): the window that has it ends it, and goes.
    let _ = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.on_news(News::Gone(2), window, cx)));
    cx.run_until_parked();
    assert!(agent_handle.update(cx, |_, _, _| ()).is_err(), "the window of an agent that is gone is gone");
    assert_eq!(read(&file).as_deref(), Some("Words of the last moment"));
}

#[gpui_kit::test]
fn the_window_of_an_agent_that_nothing_was_typed_in_makes_no_file_for_its_panel(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("agent-window-changes-nothing");
    let (_guard, handle, first) = three_tabs(cx);
    assert!(move_it(cx, handle, &first, 2));
    let (agent_handle, agent) = seat_of(cx, &first, 2);
    draw(cx, agent_handle);
    let file = type_message(cx, agent_handle, &agent, Path::new("/w-agent-window/untouched"), "");

    press_the_red_button(cx, agent_handle);
    assert!(agent_handle.update(cx, |_, _, _| ()).is_err(), "the window is gone");
    assert!(!file.exists());
}
