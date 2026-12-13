//! What the window says in the Thread that asked for an Automation, after the person answered the card (`Reply::Banner::noted`, `Workspace::banner_told`): the words stay as a plain line of that Thread, and a
//! banner that is not noted leaves the Thread alone.

use super::super::agent_door_tests::{begins_a_thread, window_of};
use super::*;
use crate::session::News;
use crate::testkit::agent_sheet::test_home::TestHome;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const THREAD: PaneId = 71;
const SHELL: PaneId = 72;

/// The server tells the window that a program asked for a banner, as the session hands it on.
fn banner(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: Option<u32>, text: &str, noted: bool) {
    let news = News::Banner { pane, title: Some("Automation".to_string()), text: text.to_string(), noted };
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.on_news(news, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The plain notes that the Thread of `pane` holds, in order.
fn thread_notes(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.read(cx).chat().map(|chat| chat.describe().into_iter().filter(|line| line.starts_with("note: ")).collect()).unwrap_or_default()
    })
}

#[gpui_kit::test]
fn the_words_of_the_answer_stay_in_the_thread_that_asked_and_a_banner_that_is_not_noted_leaves_it_alone(cx: &mut TestAppContext) {
    let home = TestHome::new("automation-answer");
    let (_guard, handle, workspace) = window_of(cx, &home, &[(THREAD, "cursio"), (SHELL, "sh")], false);
    begins_a_thread(&workspace, THREAD, "omp", &home, cx);
    let before = thread_notes(cx, &workspace, THREAD);
    banner(cx, handle, &workspace, Some(THREAD), "Made the automation \u{201c}morning\u{201d}: every 20 minutes", true);
    let said = thread_notes(cx, &workspace, THREAD);
    assert_eq!(said[before.len()..], ["note: Made the automation \u{201c}morning\u{201d}: every 20 minutes"], "{said:?}");
    banner(cx, handle, &workspace, Some(THREAD), "Not made: \u{201c}evening\u{201d}", true);
    assert_eq!(thread_notes(cx, &workspace, THREAD).len(), before.len() + 2, "a no is a quiet line of the Thread too");
    // What any other program asks to have said is no line of a Thread, and a pane that this window has not is not its to write in.
    banner(cx, handle, &workspace, Some(THREAD), "the build is green", false);
    banner(cx, handle, &workspace, Some(999), "Made the automation \u{201c}x\u{201d}: daily 02:00", true);
    assert_eq!(thread_notes(cx, &workspace, THREAD).len(), before.len() + 2, "{:?}", thread_notes(cx, &workspace, THREAD));
}

#[gpui_kit::test]
fn a_pane_that_shows_no_thread_has_the_words_as_the_note_every_pane_has(cx: &mut TestAppContext) {
    let home = TestHome::new("automation-answer-shell");
    let (_guard, handle, workspace) = window_of(cx, &home, &[(THREAD, "cursio"), (SHELL, "sh")], false);
    banner(cx, handle, &workspace, Some(SHELL), "Not made: \u{201c}morning\u{201d}", true);
    let note = cx.update(|cx| workspace.read(cx).panes[&SHELL].note.as_ref().map(|note| (note.text.clone(), note.bad)));
    assert_eq!(note, Some(("Not made: \u{201c}morning\u{201d}".to_string(), false)), "said plainly, not as a fault");
}
