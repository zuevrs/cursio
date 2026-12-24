//! The words that were typed into the Threads of a window that was closed come back each in ITS OWN Thread, whichever Thread comes up first (`build258`, F7's other way).
//!
//! A restart gives every pane a new number from the start of the new server's own count, so the number of one pane is often the number that ANOTHER pane had before
//! (`Terminal::revive` says which it was made from). The words of a Thread are kept under the number of its pane (`chat-pane::N`); a Thread that looked under the number it had
//! before (and under its own first) found, when it came up before the pane that had the number, that pane's words in its own field and let go of its own. The walks found it with
//! the number that two Threads hand on to each other. The restart now moves every key to the number its pane has now in ONE step (`ChatView::carry_drafts_of_a_restart`,
//! `Workspace::restore`), before any Thread is up. Windows are stand-ins (`quiet_workspace`), the draft folder is the test's own, and nothing is spawned.

use super::switch_quit_tests::restored;
use super::*;
use crate::chat::{Event, How};
use crate::scrollsave::{self, ChatDraft};
use gpui_kit::{AnyWindowHandle, TestAppContext};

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
    // A current draft carries its agent and folder.
    let key = crate::chat_ui::draft_owner::test_key(drafts, &key, "claude", "/w-crossing");
    scrollsave::write_chat_draft_in(drafts, &[key], &ChatDraft { text: words.into(), ..Default::default() }).unwrap();
}

fn words_under(drafts: &std::path::Path, number: u32) -> Option<String> {
    scrollsave::read_chat_draft_in(drafts, &[format!("chat-pane::{number}")]).map(|draft| draft.text)
}

/// The Thread of the pane `id` comes up: its agent says hello (`session` is what a Thread that is being loaded does not know yet) and the window makes its view.
fn comes_up(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, session: Option<&str>) {
    comes_up_with(cx, workspace, id, session, "/w-crossing", &[]);
}

/// `comes_up` for a Thread that stands in `folder` (a shell is not started in a folder that is not there) and has been told `more` after its hello.
fn comes_up_with(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, session: Option<&str>, folder: &str, more: &[Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&id].terminal.clone();
        let mut told = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: folder.into(), ready: session.is_some(), session: session.map(str::to_string) }];
        told.extend_from_slice(more);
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
    let drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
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
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("crossing-closed");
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
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("replaced-by-another-agent");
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

/// The window is closed and opened again over what it saved, on a server that counts from the start again (`Workspace::restore` over the layout of another server).
fn reopened(cx: &mut TestAppContext, guard: crate::probe::WindowGuard, workspace: &Entity<Workspace>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let mut state = cx.update(|cx| serde_json::to_value(workspace.read(cx).state(cx)).expect("the layout is written as json"));
    state["server_id"] = serde_json::json!(4_000_000_023_u64);
    let state: State = serde_json::from_value(state).expect("a layout this build reads");
    // The window that is restored takes the window lock of its own: the first window's is given back before, or the test waits on itself for ever.
    drop(guard);
    restored(cx, state)
}

/// A new tab in the window (it is the tab that the window shows then), and the number of its pane.
fn a_new_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> PaneId {
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.open_tab(None, None, window, cx);
                ws.tabs[ws.active].focused
            })
        })
        .expect("the window is open")
}

#[gpui_kit::test]
fn the_words_of_a_tab_that_was_closed_are_not_left_under_its_number_for_the_first_new_tab_after_a_restart(cx: &mut TestAppContext) {
    // The first door that fix381 left open: `drop_pane` saves the field of the Thread of a tab that is closed under its session and under the number of its pane. A tab that is brought back
    // goes back to the session, so nothing ever looks under the number again, and a restart numbers the panes again: the first new tab is given it and showed the words of a Thread that is gone.
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("closed-tab-then-a-restart");
    let (guard, handle, workspace) = restored(cx, layout(&[900, 901]));
    let closed = cx.update(|cx| workspace.read(cx).tabs[1].focused);
    comes_up(cx, &workspace, closed, Some("session-of-the-closed-tab"));
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let chat = ws.panes[&closed].chat.clone().expect("the pane shows a Thread");
                chat.update(cx, |chat, cx| chat.type_text("words of a tab that is closed", window, cx));
                ws.request_close_tab(1, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    assert!(cx.update(|cx| !workspace.read(cx).panes.contains_key(&closed)), "the tab is closed");
    let (_guard, handle, window) = reopened(cx, guard, &workspace);
    let new = a_new_tab(cx, handle, &window);
    assert_eq!(new, closed, "the first new tab after the restart is given the number of the tab that was closed");
    comes_up(cx, &window, new, None);
    assert_eq!(field_of(cx, &window, new), "", "the new tab shows nothing of the tab that was closed");
    assert_eq!(words_under(drafts.path(), closed), None, "and the number holds nothing");
    // What the closed tab kept stays for the Thread it belongs to: the key of its session holds the words, and a Thread that comes up in that session has them.
    let kept = scrollsave::read_chat_draft_in(drafts.path(), &["chat-session::session-of-the-closed-tab".to_string()]);
    assert_eq!(kept.map(|draft| draft.text).as_deref(), Some("words of a tab that is closed"), "the session of the closed tab keeps its words");
    let back = a_new_tab(cx, handle, &window);
    comes_up(cx, &window, back, Some("session-of-the-closed-tab"));
    assert_eq!(field_of(cx, &window, back), "words of a tab that is closed", "a Thread that goes back to that session finds them");
}

#[gpui_kit::test]
fn the_words_of_a_thread_put_aside_for_the_terminal_are_kept_for_its_session_and_not_under_its_number_after_a_restart(cx: &mut TestAppContext) {
    // The second door: `pick_terminal` puts the Thread aside for a plain shell and keeps its field as a draft (`replace_with_shell`), under its session and under the number of the pane it was
    // in. The shell is a pane of its own and nothing carries the number to it, so the number is nobody's; a restart numbers the panes again, and the number that no restored pane has (here the
    // tab in front of the Thread was closed, so the shell is made after the hole) goes to the first new tab.
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("put-aside-then-a-restart");
    let folder = std::env::temp_dir().to_string_lossy().into_owned();
    let (guard, handle, workspace) = restored(cx, layout(&[900, 901, 902]));
    let thread = cx.update(|cx| workspace.read(cx).tabs[2].focused);
    comes_up_with(cx, &workspace, thread, Some("session-put-aside"), &folder, &[]);
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let chat = ws.panes[&thread].chat.clone().expect("the pane shows a Thread");
                chat.update(cx, |chat, cx| chat.type_text("words that are put aside", window, cx));
                ws.request_close_tab(1, window, cx);
                ws.pick_agent(thread, crate::chat_ui::agent_list::TERMINAL, false, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    let shown: Vec<PaneId> = cx.update(|cx| workspace.read(cx).tabs.iter().map(|tab| tab.focused).collect());
    assert_eq!(shown.len(), 2, "the tab in front of the Thread was closed");
    assert!(cx.update(|cx| !workspace.read(cx).panes.contains_key(&thread) && workspace.read(cx).panes[&shown[1]].chat.is_none()), "the Thread was put aside for a plain shell");
    let (_guard, handle, window) = reopened(cx, guard, &workspace);
    let new = a_new_tab(cx, handle, &window);
    assert_eq!(new, thread, "the first new tab after the restart is given the number of the Thread that was put aside");
    comes_up(cx, &window, new, None);
    assert_eq!(field_of(cx, &window, new), "", "the new tab shows nothing of the Thread that was put aside");
    assert_eq!(words_under(drafts.path(), thread), None, "and the number holds nothing");
    // What was kept stays for the Thread it belongs to: the key of its session holds the words, and a Thread that comes up in that session has them.
    let kept = scrollsave::read_chat_draft_in(drafts.path(), &["chat-session::session-put-aside".to_string()]);
    assert_eq!(kept.map(|draft| draft.text).as_deref(), Some("words that are put aside"), "the session of the Thread that was put aside keeps its words");
    // Equal session numbers in another folder no longer give that folder the draft.
    let other = a_new_tab(cx, handle, &window);
    comes_up(cx, &window, other, Some("session-put-aside"));
    assert_eq!(field_of(cx, &window, other), "");
    let back = a_new_tab(cx, handle, &window);
    comes_up_with(cx, &window, back, Some("session-put-aside"), &folder, &[]);
    assert_eq!(field_of(cx, &window, back), "words that are put aside", "a Thread that goes back to that session finds them");
}

#[gpui_kit::test]
fn the_edit_of_a_message_of_a_thread_that_went_on_with_another_agent_goes_with_the_switch(cx: &mut TestAppContext) {
    // What fix381 let go of with the words is the whole draft of the replaced Thread, which holds the edits of its messages and the one that is open (`ChatDraft::edits`): the Thread of the other
    // agent is not that conversation and has no such message, so none of it stays under the number of the old pane or under its session.
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("replaced-with-an-edit-open");
    let (_guard, handle, workspace) = restored(cx, layout(&[900]));
    let old = cx.update(|cx| workspace.read(cx).tabs[0].focused);
    let said = [
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Answer.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    comes_up_with(cx, &workspace, old, Some("session-with-an-edit"), "/w-crossing", &said);
    let new = handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let chat = ws.panes[&old].chat.clone().expect("the pane shows a Thread");
                chat.update(cx, |chat, cx| {
                    chat.type_text("words in the field", window, cx);
                    assert!(chat.open_edit(0, window, cx), "his message can be edited");
                    chat.type_text(" and more", window, cx);
                    assert_eq!(chat.editing_draft(cx), Some((0, "first and more".to_string())), "the words went into the box that edits his message");
                });
                ws.replace_chat_in_pane(old, "true", None, "Codex".to_string(), &[], String::new(), None, None, window, cx)
            })
        })
        .expect("the window is open")
        .expect("the Thread goes on in a pane of its own");
    cx.run_until_parked();
    let (field, edit) = cx.update(|cx| {
        let chat = workspace.read(cx).panes[&new].chat.clone().expect("the new pane shows a Thread");
        let chat = chat.read(cx);
        (chat.draft(cx), chat.editing_draft(cx))
    });
    assert_eq!(field, "words in the field", "the words of the field went on");
    assert_eq!(edit, None, "the box that edited a message of the old conversation did not");
    let pane = scrollsave::read_chat_draft_in(drafts.path(), &[format!("chat-pane::{old}")]);
    assert_eq!(pane, None, "nothing of the old Thread, its edit included, stays under the number of its pane");
    let session = scrollsave::read_chat_draft_in(drafts.path(), &["chat-session::session-with-an-edit".to_string()]);
    assert_eq!(session, None, "nor under its session");
    // A Thread that comes up in that session shows no edit and no words.
    let again = a_new_tab(cx, handle, &workspace);
    comes_up_with(cx, &workspace, again, Some("session-with-an-edit"), "/w-crossing", &said);
    let (field, edit) = cx.update(|cx| {
        let chat = workspace.read(cx).panes[&again].chat.clone().expect("the pane shows a Thread");
        let chat = chat.read(cx);
        (chat.draft(cx), chat.editing_draft(cx))
    });
    assert_eq!((field.as_str(), edit), ("", None), "the Thread that comes up in the old session finds neither");
}

// ---- the message that waits for its moment follows its Thread through the same restart ----------------------------------------------------------

/// The message that waits for its moment, as the Thread of the conversation `session` set it before its window was closed.
fn waiting(session: &str, id: &str) -> crate::send_later::Later {
    crate::send_later::Later {
        id: id.into(),
        due: 1_800_007_200,
        basis: crate::send_later::Basis::Clock { zone: "Europe/Moscow".into() },
        words: format!("the message of {session}"),
        chips: Vec::new(),
        files: Vec::new(),
        who: crate::send_policy::Who { host: String::new(), project: "/w-crossing".into(), agent: "Claude".into(), account: String::new(), session: Some(session.into()) },
        model: String::new(),
        rights: crate::send_later::Rights::default(),
        made: 1_800_000_000,
        state: crate::send_later::State::Waiting,
    }
}

/// The Thread of the pane `id` says which conversation it is in, as the agent does once it has loaded it.
fn says_its_conversation(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, session: &str) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&id].terminal.clone();
        let told = [Event::Hello { who: "Claude".into(), cwd: "/w-crossing".into(), ready: true, session: Some(session.to_string()) }];
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
    });
    cx.run_until_parked();
}

/// The id of the message that the Thread of the pane `id` holds after its window's tick has looked at it, a moment before the message is due.
fn message_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Option<String> {
    cx.update(|cx| {
        let chat = workspace.read(cx).panes[&id].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |chat, cx| chat.later_look(1_800_000_100, cx));
        chat.read(cx).later_item().map(|later| later.id.clone())
    })
}

/// The ids of the messages that the file of `key` holds.
fn messages_under(drafts: &std::path::Path, key: String) -> Vec<String> {
    crate::later_kept::read_in(drafts, &[key]).into_iter().map(|later| later.id).collect()
}

/// What stands in the way of the file of the first Thread's new number when the restart carries the messages to the numbers that the panes have now.
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    /// Nothing: every file can be put where it goes.
    No,
    /// A folder stands where the file would be, and stays: the carry cannot be made whole, and no Thread is given a message by it.
    Stays,
    /// The same folder, gone by the time that the carry is asked again, before any Thread is up to look under a number.
    Mended,
}

/// Two Threads whose numbers cross (`crossing`), each with a message that waits for its moment: the files that the window before left stand under the session of each and under the number that its pane had. They
/// come up in the order that `b_first` says, with no conversation named yet, and then each names its own. Where `fault` says so, a folder stands where the file of the first Thread's new number would be put, so that the
/// carry cannot be made whole: the files stand as they stood, and the same carry asked again once the folder is gone (`Fault::Mended`) hands both on, once.
fn crossing_messages(cx: &mut TestAppContext, label: &str, b_first: bool, fault: Fault) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
    let made = numbers_made(cx, 2);
    let (a_now, b_now) = (made[0], made[1]);
    // The window before had them as `b_now` and the one after it: the first Thread is the one that has the number the second has now.
    let (a_before, b_before) = (b_now, b_now + 1);
    for (session, id, number) in [("sess-a", "a-1", a_before), ("sess-b", "b-1", b_before)] {
        let later = waiting(session, id);
        // Timed messages and drafts use the same owned keys.
        let keys = [format!("chat-session::{session}"), format!("chat-pane::{number}")]
            .map(|key| crate::chat_ui::draft_owner::test_key(drafts.path(), &key, "claude", "/w-crossing"));
        crate::later_kept::write_in(drafts.path(), &keys, Some(&later)).unwrap();
    }
    // Claim the destination before obstructing it. An unclaimed record would
    // be left in place and the write would go to the alternative slot.
    let target = crate::chat_ui::draft_owner::test_key(drafts.path(), &format!("chat-pane::{a_now}"), "claude", "/w-crossing");
    let obstacle = crate::later_kept::path(drafts.path(), &target);
    if fault != Fault::No {
        std::fs::create_dir_all(&obstacle).unwrap();
    }
    let (_guard, _handle, workspace) = restored(cx, layout(&[a_before, b_before]));
    let ids: Vec<PaneId> = cx.update(|cx| workspace.read(cx).tabs.iter().map(|tab| tab.focused).collect());
    assert_eq!(ids, vec![a_now, b_now], "the restart made the two panes again, in the order of the tabs");
    let when = format!(
        "{}, {}",
        if b_first { "the second came up first" } else { "the first came up first" },
        match fault {
            Fault::No => "all could",
            Fault::Stays => "a file could not be put in its place",
            Fault::Mended => "a file could not be put in its place and the carry was asked again",
        }
    );
    if fault == Fault::No {
        assert_eq!(messages_under(drafts.path(), format!("chat-pane::{b_now}")), ["b-1"], "the number of the second Thread holds its own message, and not the one of the first that stood there ({when})");
        assert!(messages_under(drafts.path(), format!("chat-pane::{b_before}")).is_empty(), "and the number that only the second had before holds nothing ({when})");
        assert_eq!(messages_under(drafts.path(), format!("chat-pane::{a_now}")), ["a-1"], "the first Thread's message went to its new number ({when})");
    } else {
        // A carry that cannot be made whole changes nothing: no file went over another, and no number was let go of while its message is still to be moved.
        assert_eq!(messages_under(drafts.path(), format!("chat-pane::{b_now}")), ["a-1"], "what the first Thread left stands where it stood, and is not written over ({when})");
        assert_eq!(messages_under(drafts.path(), format!("chat-pane::{b_before}")), ["b-1"], "and so does what the second left ({when})");
    }
    if fault == Fault::Mended {
        std::fs::remove_dir(&obstacle).unwrap();
        ChatView::carry_drafts_of_a_restart("", &[(a_before, a_now), (b_before, b_now)]);
        assert_eq!(messages_under(drafts.path(), format!("chat-pane::{a_now}")), ["a-1"], "asked again, the first Thread's message goes to its new number ({when})");
        assert_eq!(messages_under(drafts.path(), format!("chat-pane::{b_now}")), ["b-1"], "and the second Thread's to its own, over the first's, once ({when})");
        assert!(messages_under(drafts.path(), format!("chat-pane::{b_before}")).is_empty(), "and the number that only the second had before holds nothing ({when})");
    }
    assert_eq!(messages_under(drafts.path(), "chat-session::sess-a".to_string()), ["a-1"], "no number moves what the key of a session holds ({when})");
    assert_eq!(messages_under(drafts.path(), "chat-session::sess-b".to_string()), ["b-1"], "...({when})");
    let order = if b_first { [b_now, a_now] } else { [a_now, b_now] };
    for id in order {
        comes_up(cx, &workspace, id, None);
    }
    for id in [a_now, b_now] {
        assert_eq!(message_of(cx, &workspace, id), None, "a Thread that has not said its conversation takes no message: the number of its pane may have been another Thread's ({when})");
    }
    for id in order {
        says_its_conversation(cx, &workspace, id, if id == a_now { "sess-a" } else { "sess-b" });
    }
    assert_eq!(message_of(cx, &workspace, a_now).as_deref(), Some("a-1"), "the first Thread has its own message ({when})");
    assert_eq!(message_of(cx, &workspace, b_now).as_deref(), Some("b-1"), "the second Thread has its own message ({when})");
}

#[gpui_kit::test]
fn two_threads_whose_numbers_cross_keep_their_own_waiting_messages_when_the_second_comes_up_first(cx: &mut TestAppContext) {
    crossing_messages(cx, "crossing-later-b-first", true, Fault::No);
}

#[gpui_kit::test]
fn two_threads_whose_numbers_cross_keep_their_own_waiting_messages_when_the_first_comes_up_first(cx: &mut TestAppContext) {
    crossing_messages(cx, "crossing-later-a-first", false, Fault::No);
}

/// The pin of this test said that the second message was carried over the first one's file when the first could not be put in its place. That left the first Thread with its session's file alone, and a carry that was
/// asked again then moved what was left the wrong way: the carry now changes nothing where it cannot be made whole, and the Threads take theirs by their conversations.
#[gpui_kit::test]
fn two_threads_whose_numbers_cross_keep_their_own_waiting_messages_when_the_carry_to_the_numbers_cannot_be_made(cx: &mut TestAppContext) {
    crossing_messages(cx, "crossing-later-broken", true, Fault::Stays);
}

#[gpui_kit::test]
fn two_threads_whose_numbers_cross_keep_their_own_waiting_messages_when_the_carry_is_asked_again_after_the_fault_is_gone(cx: &mut TestAppContext) {
    crossing_messages(cx, "crossing-later-mended", false, Fault::Mended);
}
