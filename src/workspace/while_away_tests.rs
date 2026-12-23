//! What a window knows of each pane for the list of what happened while away (`while_away.rs`): how many messages of the agent came after the last look at its Thread, the mute of its tab, the
//! project its folder is in, and when the palette has a row for the list. The windows are GPUI's test platform with a session that is closed; the panes are stand-ins and nothing is started.

use super::thread_export_tests::{a_terminal_and_a_thread, conversation, hears};
use super::while_away::AwayRead;
use super::*;
use crate::chat::Event;
use gpui_kit::TestAppContext;

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

/// What the window says of the pane `pane`, for the list.
fn read_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> AwayRead {
    cx.update(|cx| workspace.read(cx).away_reads(cx)).into_iter().find(|read| read.key.1 == pane).expect("the pane is read")
}

/// The reader has watched the Thread of `pane` to its end: all that it holds is read.
fn read_to_the_end(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| {
        let chat = workspace.read(cx).panes[&pane].chat.clone().expect("a pane that shows a Thread");
        chat.update(cx, |chat, cx| chat.read_to_the_end_for_test(cx));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_messages_that_came_after_the_last_look_are_counted_for_the_thread_and_for_no_other_pane(cx: &mut TestAppContext) {
    // Nobody is looking at the window: a Thread that is in front is not read by being drawn.
    crate::notify::pretend_active(Some(false));
    let (_guard, _handle, workspace, terminal, thread) = a_terminal_and_a_thread(cx);
    hears(cx, &workspace, thread, conversation());
    read_to_the_end(cx, &workspace, thread);
    assert_eq!(read_of(cx, &workspace, thread).news, 0, "a Thread that was watched to its end has nothing that is new");

    hears(cx, &workspace, thread, vec![said("Found the cause."), said("Fixed it.")]);
    assert_eq!(read_of(cx, &workspace, thread).news, 2, "the two things that the agent said since the last look");
    assert_eq!(read_of(cx, &workspace, terminal).news, 0, "a Terminal has no Thread to count");

    read_to_the_end(cx, &workspace, thread);
    assert_eq!(read_of(cx, &workspace, thread).news, 0, "and they are not counted once they have been read");
}

#[gpui_kit::test]
fn a_pane_says_whether_it_rang_whether_its_tab_is_muted_and_which_project_it_is_in(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(false));
    let (_guard, _handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    let read = read_of(cx, &workspace, thread);
    assert!(!read.unseen && !read.tab_muted && read.project.is_none(), "a pane that has done nothing says nothing");

    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.ring_for_test(thread);
            ws.set_project_for_test(thread, "/w/work/app");
            ws.mute_tab_of_pane_for_test(thread, true, cx);
        })
    });
    let read = read_of(cx, &workspace, thread);
    assert!(read.unseen && !read.in_view, "it rang while nobody looked");
    assert!(read.tab_muted, "its tab is muted");
    assert_eq!(read.project, Some(("app".to_string(), PathBuf::from("/w/work/app"))), "the project is named as the window names it, and says where it is");
    assert_eq!(read.key, (None, thread));
    assert_eq!(read.server, cx.update(|cx| workspace.read(cx).session.server_id()), "the server that numbered the pane is the one that the window is on");
}

#[gpui_kit::test]
fn the_palette_has_a_row_for_the_list_only_where_something_may_have_been_missed(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(false));
    let (_guard, _handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    let offered = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).may_have_news_while_away(cx));
    assert!(!offered(cx), "nothing rang, nothing waits and there is no other computer: the row would only say that there is nothing");

    cx.update(|cx| workspace.update(cx, |ws, _| {
        ws.queue_view.insert(thread, crate::waiting::Standing::Asks("Name?".into()));
    }));
    assert!(offered(cx), "a queued question can precede the agent's waiting status");
    cx.update(|cx| workspace.update(cx, |ws, _| {
        ws.queue_view.insert(thread, crate::waiting::Standing::Answered);
    }));
    assert!(!offered(cx), "an acknowledged question alone is no longer news");

    cx.update(|cx| workspace.update(cx, |ws, _| ws.ring_for_test(thread)));
    assert!(offered(cx), "a pane rang while nobody looked");

    cx.update(|cx| workspace.update(cx, |ws, cx| ws.mute_tab_of_pane_for_test(thread, true, cx)));
    assert!(!offered(cx), "a pane whose tab is muted is not news");

    cx.update(|cx| workspace.update(cx, |ws, cx| ws.mute_tab_of_pane_for_test(thread, false, cx)));
    assert!(offered(cx), "and it is again when it is let speak");
}
