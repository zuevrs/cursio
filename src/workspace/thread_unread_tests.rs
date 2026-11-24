//! `Mark as unread` (the head menu of a Thread, `thread_unread.rs`; b3289): the line is in the head menu of a Thread whose last turn has work that was looked at, in the group of the lines that
//! carry a session on, and in no other menu; a press brings the Thread's `New` line back over that work, and the line is not offered while the `New` line stands. The windows are GPUI's test
//! platform whose session is closed: nothing is spawned.

use super::thread_export_tests::{a_terminal_and_a_thread, conversation, hears, keys_of, rows, show};
use super::*;
use crate::workspace::pane_view::HeaderMenuDo;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const LINE: &str = "mark-thread-unread";

/// The reader has watched the Thread of `pane` to its end: all that it holds is read.
fn read_to_the_end(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| {
        let chat = workspace.read(cx).panes[&pane].chat.clone().expect("a pane that shows a Thread");
        chat.update(cx, |chat, cx| chat.read_to_the_end_for_test(cx));
    });
    cx.run_until_parked();
}

fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.header_menu_do(HeaderMenuDo::MarkThreadUnread, pane, window, cx))).expect("the window is open");
}

/// Whether the `New` line is drawn in the frames that follow: the names that an earlier frame left are forgotten first.
fn new_line_after_frames(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> bool {
    crate::probe::forget();
    show(cx, handle, workspace, 1);
    crate::probe::drawn_of("chat-new-line").is_some()
}

#[gpui_kit::test]
fn the_head_menu_of_a_thread_has_mark_as_unread_where_its_last_turn_has_work_that_was_looked_at_and_no_other_pane_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    assert!(!rows(cx, &workspace, thread).is_empty(), "the pane has a place, so its menu has lines to read");
    assert!(!rows(cx, &workspace, thread).iter().any(|(_, key, _, _)| key == LINE), "a Thread with nothing said has nothing to mark");
    hears(cx, &workspace, thread, conversation());
    show(cx, handle, &workspace, 1);
    read_to_the_end(cx, &workspace, thread);
    let line = rows(cx, &workspace, thread).into_iter().find(|(_, key, _, _)| key == LINE).expect("the line is in the head menu of the Thread");
    assert!(!line.0.trim().is_empty(), "the line has a label");
    assert_eq!((line.2, line.3), (HeaderMenuDo::MarkThreadUnread, true));
    // It stands in the group of the lines that carry a session on, after the lines for the document. MENDED to the new fact: the Export lines of the Sessions pack a (`Export Thread...` and `Export Thread as markdown...`)
    // came into the menu after the Copy line while this pack was built, so the last of the three is the one that the mark follows.
    let keys = keys_of(cx, &workspace, thread);
    let (document, mark) = (keys.iter().position(|key| key == "export-thread-markdown"), keys.iter().position(|key| key == LINE));
    assert!(mark.is_some() && document.is_some_and(|at| Some(at + 1) == mark), "{keys:?}");
    // A Terminal in front has its own menu and no Thread to mark.
    show(cx, handle, &workspace, 0);
    let terminal_keys = keys_of(cx, &workspace, terminal);
    assert!(!terminal_keys.is_empty() && !terminal_keys.iter().any(|key| key == LINE), "a Terminal has no Thread to mark: {terminal_keys:?}");
}

#[gpui_kit::test]
fn a_press_brings_the_new_line_back_over_the_last_turn_and_the_line_is_not_offered_while_it_stands(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    hears(cx, &workspace, thread, conversation());
    show(cx, handle, &workspace, 1);
    read_to_the_end(cx, &workspace, thread);
    assert!(!new_line_after_frames(cx, handle, &workspace), "a Thread that was watched has no New line");
    choose(cx, handle, &workspace, thread);
    assert!(new_line_after_frames(cx, handle, &workspace), "the press brought it back");
    assert!(!rows(cx, &workspace, thread).iter().any(|(_, key, _, _)| key == LINE), "and the line of the menu is not offered while it stands");
}

#[gpui_kit::test]
fn a_press_does_nothing_where_the_pane_is_gone_shows_no_thread_or_has_nothing_to_mark(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal, thread) = a_terminal_and_a_thread(cx);
    // A menu that was open when its pane closed, a pane that shows no Thread, and a Thread that has said nothing.
    choose(cx, handle, &workspace, 9_999);
    choose(cx, handle, &workspace, terminal);
    choose(cx, handle, &workspace, thread);
    assert!(!new_line_after_frames(cx, handle, &workspace), "nothing was marked");
}
