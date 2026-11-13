//! The words that were typed into the Threads of a window that was closed come back each in ITS OWN Thread, whichever Thread comes up first (`build258`, F7's other way).
//!
//! A restart gives every pane a new number from the start of the new server's own count, so the number of one pane is often the number that ANOTHER pane had before
//! (`Terminal::revive` says which it was made from). The words of a Thread are kept under the number of its pane (`chat-pane::N`); a Thread that looked under the number it had
//! before (and under its own first) found, when it came up before the pane that had the number, that pane's words in its own field and let go of its own. The walks found it with
//! the number that two Threads hand on to each other. The restart now moves every key to the number its pane has now in ONE step (`ChatView::carry_drafts_of_a_restart`,
//! `Workspace::restore`), before any Thread is up. Windows are stand-ins (`quiet_workspace`), the draft folder is the test's own, and nothing is spawned.

use super::switch_quit_tests::restored;
use super::*;
use crate::chat::Event;
use crate::scrollsave::{self, ChatDraft};
use gpui_kit::TestAppContext;

/// A layout that another server saved: a tab of one plain shell for each of `old`, which are the numbers the panes had.
fn layout(old: &[u32]) -> State {
    let tabs: Vec<serde_json::Value> = old.iter().map(|pane| serde_json::json!({ "root": { "leaf": { "pane": pane, "cwd": null } }, "focused": pane })).collect();
    let text = serde_json::json!({ "server_id": 4_000_000_058_u64, "active": 0, "tabs": tabs }).to_string();
    serde_json::from_str(&text).expect("a layout this build reads")
}

/// The numbers that the window of this test gives the panes of `count` tabs when it restores a layout: its own server counts, and the test never assumes where from.
fn numbers_made(cx: &mut TestAppContext, count: u32) -> Vec<u32> {
    let old: Vec<u32> = (0..count).map(|n| 900 + n).collect();
    let (_guard, _handle, workspace) = restored(cx, layout(&old));
    cx.update(|cx| workspace.read(cx).tabs.iter().map(|tab| tab.focused).collect())
}

fn write_words(drafts: &std::path::Path, key: String, words: &str) {
    scrollsave::write_chat_draft_in(drafts, &[key], &ChatDraft { text: words.into(), ..Default::default() }).unwrap();
}

fn words_under(drafts: &std::path::Path, number: u32) -> Option<String> {
    scrollsave::read_chat_draft_in(drafts, &[format!("chat-pane::{number}")]).map(|draft| draft.text)
}

/// The Thread of the pane `id` comes up: its agent says hello (`session` is what a Thread that is being loaded does not know yet) and the window makes its view.
fn comes_up(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, session: Option<&str>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&id].terminal.clone();
        let told = [Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w-crossing".into(), ready: session.is_some(), session: session.map(str::to_string) }];
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
    });
    cx.run_until_parked();
}

fn field_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> String {
    cx.update(|cx| {
        let chat = workspace.read(cx).panes[&id].chat.clone().expect("the pane shows a Thread");
        chat.read(cx).draft(cx)
    })
}

/// Two Threads whose numbers cross: the second has now the number that the first had before, and the first has the lower number. Each had words. They come up in the order
/// `b_first` says, with their sessions known (`known`: the words were kept under the session as well) or not yet, as a Thread that is still being loaded.
fn crossing(cx: &mut TestAppContext, label: &str, b_first: bool, known: bool) {
    let drafts = scrollsave::use_test_draft_dir(label);
    let made = numbers_made(cx, 2);
    let (a_now, b_now) = (made[0], made[1]);
    // The window before had them as `b_now` and the one after it: the first Thread is the one that has the number the second has now.
    let (a_before, b_before) = (b_now, b_now + 1);
    write_words(drafts.path(), format!("chat-pane::{a_before}"), "words of the first Thread");
    write_words(drafts.path(), format!("chat-pane::{b_before}"), "words of the second Thread");
    if known {
        write_words(drafts.path(), "chat-session::sess-a".to_string(), "words of the first Thread");
        write_words(drafts.path(), "chat-session::sess-b".to_string(), "words of the second Thread");
    }
    let (_guard, _handle, workspace) = restored(cx, layout(&[a_before, b_before]));
    let ids: Vec<PaneId> = cx.update(|cx| workspace.read(cx).tabs.iter().map(|tab| tab.focused).collect());
    assert_eq!(ids, vec![a_now, b_now], "the restart made the two panes again, in the order of the tabs");
    let order = if b_first { [b_now, a_now] } else { [a_now, b_now] };
    for id in order {
        let session = known.then_some(if id == a_now { "sess-a" } else { "sess-b" });
        comes_up(cx, &workspace, id, session);
    }
    let when = if b_first { "the second came up first" } else { "the first came up first" };
    assert_eq!(field_of(cx, &workspace, a_now), "words of the first Thread", "the first Thread has its own words ({when})");
    assert_eq!(field_of(cx, &workspace, b_now), "words of the second Thread", "the second Thread has its own words ({when})");
    assert_eq!(words_under(drafts.path(), a_now).as_deref(), Some("words of the first Thread"), "each is kept under its own number now ({when})");
    assert_eq!(words_under(drafts.path(), b_now).as_deref(), Some("words of the second Thread"), "...({when})");
    assert_eq!(words_under(drafts.path(), b_before), None, "and the number that only the second had before is let go of: the next new tab is given it ({when})");
}

#[gpui_kit::test]
fn two_threads_whose_numbers_cross_in_a_restart_keep_their_own_words_when_the_second_comes_up_first(cx: &mut TestAppContext) {
    crossing(cx, "crossing-b-first", true, false);
}

#[gpui_kit::test]
fn two_threads_whose_numbers_cross_in_a_restart_keep_their_own_words_when_the_first_comes_up_first(cx: &mut TestAppContext) {
    crossing(cx, "crossing-a-first", false, false);
}

#[gpui_kit::test]
fn threads_that_know_their_sessions_keep_their_own_words_when_the_numbers_cross(cx: &mut TestAppContext) {
    // A Thread whose session is known when it comes up reads the key of the session first: the numbers are no matter to it, and the move of the keys takes nothing away.
    crossing(cx, "crossing-known", true, true);
}

#[gpui_kit::test]
fn the_number_of_a_tab_that_was_closed_holds_nothing_for_the_pane_that_is_given_it(cx: &mut TestAppContext) {
    // A tab that was closed leaves its words under its number. The restart gives that number to a pane that was not that tab's: its field is its own words, or none.
    let drafts = scrollsave::use_test_draft_dir("crossing-closed");
    let made = numbers_made(cx, 2);
    let (a_now, b_now) = (made[0], made[1]);
    write_words(drafts.path(), format!("chat-pane::{b_now}"), "words of a tab that was closed");
    let (_guard, _handle, workspace) = restored(cx, layout(&[b_now + 5, b_now + 6]));
    for id in [a_now, b_now] {
        comes_up(cx, &workspace, id, None);
    }
    assert_eq!(field_of(cx, &workspace, b_now), "", "the pane that is given the number of a tab that was closed does not show its words");
    assert_eq!(words_under(drafts.path(), b_now), None, "and the number holds nothing");
}

#[gpui_kit::test]
fn the_words_of_a_thread_that_went_on_with_another_agent_are_not_left_under_the_number_of_the_pane_it_was_in(cx: &mut TestAppContext) {
    // Walk 18 of the random walks: the field of a Thread goes on, in memory, to the Thread of the other agent that takes its pane (`replace_chat_in_pane`), but the pane that was let go of
    // had saved the words under its number and its session. A restart numbers the panes again, so the first new tab after it is given that number and showed the words.
    let drafts = scrollsave::use_test_draft_dir("replaced-by-another-agent");
    let (_guard, handle, workspace) = restored(cx, layout(&[900]));
    let old = cx.update(|cx| workspace.read(cx).tabs[0].focused);
    comes_up(cx, &workspace, old, Some("session-of-the-first"));
    let new = handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let chat = ws.panes[&old].chat.clone().expect("the pane shows a Thread");
                chat.update(cx, |chat, cx| chat.type_text("words that go on", window, cx));
                ws.replace_chat_in_pane(old, "true", None, "Codex".to_string(), &[], String::new(), None, None, window, cx)
            })
        })
        .expect("the window is open")
        .expect("the Thread goes on in a pane of its own");
    cx.run_until_parked();
    assert_ne!(new, old, "the Thread of the other agent has a pane of its own");
    assert_eq!(field_of(cx, &workspace, new), "words that go on", "the words went on in the field of the Thread that took the pane");
    assert_eq!(words_under(drafts.path(), old), None, "and the number of the pane that was let go of holds nothing: the first new tab after a restart is given it");
    let session = scrollsave::read_chat_draft_in(drafts.path(), &["chat-session::session-of-the-first".to_string()]);
    assert_eq!(session, None, "nor does the session that the Thread was in");
}
