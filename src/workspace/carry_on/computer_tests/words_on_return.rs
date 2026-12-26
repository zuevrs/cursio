//! The words that a person left half written in the Threads of a Computer are in the Threads that take their places when the Computer's session server is replaced while its window stays
//! open (`Workspace::carry_on_lost`): the keys they are kept under are the Computer's (`chat-pane:<computer>:<number>`), the number is the new pane's, and the words that this Mac has under
//! the same numbers are neither read by those Threads nor moved. No agent runs: a Thread is a pane that has heard its `Hello`.

use super::*;
use crate::chat;
use crate::scrollsave::{self, ChatDraft};

/// The panes `ids` hear that their server is gone, as each does when the link comes up with another server (`Incoming::Lost`).
fn gone_with_the_server(cx: &mut TestAppContext, ws: &Entity<Workspace>, ids: &[PaneId]) {
    cx.update(|cx| {
        let terminals: Vec<Entity<Terminal>> = ids.iter().map(|id| ws.read(cx).panes[id].terminal.clone()).collect();
        for terminal in terminals {
            terminal.update(cx, |terminal, _| terminal.lost = true);
        }
    });
}

/// The panes of the first tab, in the order they stand.
fn leaves(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| ws.read(cx).tabs[0].root.leaves())
}

/// The window looks at its panes, as it does when the pause after the link came up has passed.
fn replaced(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.carry_on_lost(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Pane `id` is the Thread of `agent`, in `session`: it has heard the agent's hello, and the window makes the view of it.
fn in_a_thread(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: PaneId, session: &str) {
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            // The remote agent must announce its account before a draft can be restored.
            use crate::vendors::session_actions::{Route, Said};
            terminal.hears(&[
                chat::Event::Reset,
                chat::Event::Hello { who: "Claude".into(), cwd: "/tmp".into(), ready: true, session: Some(session.into()) },
                chat::Event::Declared { said: Said::starting(1, "claude", Route::Acp) },
            ], cx);
        });
    });
    cx.run_until_parked();
}

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, id: PaneId, words: &str) {
    let chat = cx.update(|cx| ws.read(cx).panes[&id].chat.clone().expect("the pane shows a Thread"));
    handle.update(cx, |_, window, cx| chat.update(cx, |view, cx| view.type_text(words, window, cx))).expect("the window is open");
}

fn field(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: PaneId) -> String {
    cx.update(|cx| ws.read(cx).panes[&id].chat.clone().expect("the pane shows a Thread").read(cx).draft(cx))
}

fn keep(drafts: &Path, key: &str, words: &str) {
    scrollsave::write_chat_draft_in(drafts, &[key.to_string()], &ChatDraft { text: words.into(), ..Default::default() }).unwrap();
}

fn kept(drafts: &Path, key: &str) -> Option<String> {
    scrollsave::read_chat_draft_in(drafts, &[key.to_string()]).map(|draft| draft.text)
}

#[gpui_kit::test]
fn the_words_half_written_in_the_threads_of_a_computer_whose_server_was_replaced_are_in_the_threads_that_take_their_places(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-return-words");
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None), (11, None)]), Given::default());
    // The panes of this window are a Computer's: its session says whose server holds them.
    cx.update(|cx| ws.read(cx).session.set_machine_for_test("build-box"));
    let before = leaves(cx, &ws);
    in_a_thread(cx, &ws, before[0], "sess-return-1");
    in_a_thread(cx, &ws, before[1], "sess-return-2");
    type_in(cx, handle, &ws, before[0], "first half written");
    type_in(cx, handle, &ws, before[1], "second half written");
    // This Mac has a pane of the number that the first one had, with words of its own.
    keep(drafts.path(), &format!("chat-pane::{}", before[0]), "words of this Mac");

    gone_with_the_server(cx, &ws, &before);
    replaced(cx, handle, &ws);
    let after = leaves(cx, &ws);
    assert!(after.iter().all(|id| !before.contains(id)), "each pane is made again: {before:?} became {after:?}");
    // And one with the number that the first has now.
    keep(drafts.path(), &format!("chat-pane::{}", after[0]), "other words of this Mac");

    in_a_thread(cx, &ws, after[0], "sess-return-1");
    in_a_thread(cx, &ws, after[1], "sess-return-2");
    assert_eq!(field(cx, &ws, after[0]), "first half written", "the Thread that takes the place of the first has the words that were in it");
    assert_eq!(field(cx, &ws, after[1]), "second half written", "and the second its own");
    assert_eq!(kept(drafts.path(), &format!("chat-pane::{}", before[0])).as_deref(), Some("words of this Mac"), "the words of this Mac's pane of the old number are where they were");
    assert_eq!(kept(drafts.path(), &format!("chat-pane::{}", after[0])).as_deref(), Some("other words of this Mac"), "and those of its pane of the new one");
    assert_eq!(kept(drafts.path(), &format!("chat-pane:build-box:{}", before[0])), None, "the number of a pane that is gone is nobody's on the Computer");
}

#[gpui_kit::test]
fn closing_the_tab_of_a_thread_of_a_computer_lets_go_of_its_number_there_and_never_of_the_same_number_here(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-close-words");
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None), (11, None)]), Given::default());
    cx.update(|cx| ws.read(cx).session.set_machine_for_test("build-box"));
    let before = leaves(cx, &ws);
    in_a_thread(cx, &ws, before[0], "sess-close-1");
    type_in(cx, handle, &ws, before[0], "words in the pane that is closed");
    keep(drafts.path(), &format!("chat-pane::{}", before[0]), "words of this Mac");

    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.close_pane_of_test(before[0], window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(cx.update(|cx| !ws.read(cx).panes.contains_key(&before[0])), "the pane is closed");
    assert_eq!(kept(drafts.path(), &format!("chat-pane:build-box:{}", before[0])), None, "the number of the pane that is gone is nobody's on the Computer");
    assert_eq!(
        kept(drafts.path(), "chat-session:build-box:sess-close-1").as_deref(),
        Some("words in the pane that is closed"),
        "the words stay for the Thread's session: a tab that is brought back goes back to it"
    );
    assert_eq!(kept(drafts.path(), &format!("chat-pane::{}", before[0])).as_deref(), Some("words of this Mac"), "and the pane of this Mac that has the number is not the one that was closed");
}
