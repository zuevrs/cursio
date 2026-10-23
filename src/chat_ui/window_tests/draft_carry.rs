//! The draft of a pane that is switched goes on to the pane that takes its place (`ChatView::carry_draft`, `fix36_draft_unspoken_switch`).
//!
//! The window carries it when a Thread is switched to the agent's own screen and back (`Workspace::replace_for_switch`, tested with the whole
//! window in `workspace/switch_draft_tests.rs`). What is tested here is the carry itself, on the files that drafts are kept in, and what a Thread
//! that is sent from leaves for the next trip.

use super::*;
use crate::scrollsave::{self, ChatDraft, SavedEdit};
use crate::session::Session;
use crate::wire::PaneInfo;

/// The key of the draft of the Thread in pane `pane`, on this computer (what `ChatView::current_draft_keys` names).
fn key(pane: u32) -> Vec<String> {
    vec![format!("chat-pane::{pane}")]
}

/// The draft of a Thread that has said nothing: words and a file.
fn words_and_a_file() -> ChatDraft {
    ChatDraft { text: "look at this before you begin".into(), files: vec!["/w/notes.md".into()], ..Default::default() }
}

/// What the draft files of `state` hold for `keys`.
fn read(state: &std::path::Path, keys: &[String]) -> Option<ChatDraft> {
    scrollsave::read_chat_draft_in(state, keys)
}

#[test]
fn a_draft_goes_to_the_key_of_the_pane_that_takes_the_place_and_is_taken_from_the_key_of_the_one_that_goes() {
    let drafts = scrollsave::use_test_draft_dir("carry-moves");
    let state = drafts.path();
    scrollsave::write_chat_draft_in(state, &key(3), &words_and_a_file()).unwrap();
    ChatView::carry_draft("", 3, 24);
    assert_eq!(read(state, &key(24)), Some(words_and_a_file()), "the pane that follows has the words and the file");
    assert_eq!(read(state, &key(3)), None, "and the pane that went has them no more: they are found once");
    // And on again, to a pane that follows that one (a screen that was switched back before it was up has no Thread to find them in).
    ChatView::carry_draft("", 24, 31);
    assert_eq!(read(state, &key(31)), Some(words_and_a_file()));
    assert_eq!(read(state, &key(24)), None);
}

#[test]
fn what_is_carried_a_second_time_from_the_same_pane_is_nothing() {
    let drafts = scrollsave::use_test_draft_dir("carry-once");
    let state = drafts.path();
    scrollsave::write_chat_draft_in(state, &key(3), &words_and_a_file()).unwrap();
    ChatView::carry_draft("", 3, 24);
    // The Thread of pane 24 was sent from, and its field and its draft are empty again.
    scrollsave::clear_draft_in(state, &key(24));
    ChatView::carry_draft("", 3, 31);
    assert_eq!(read(state, &key(31)), None, "what was taken is not there to be taken again");
}

#[test]
fn what_belongs_to_the_conversation_that_is_left_does_not_go_with_the_words() {
    let drafts = scrollsave::use_test_draft_dir("carry-edits");
    let state = drafts.path();
    // A Thread has the words of a message that is being edited, and the edit of another: they are of its messages, which the next Thread has not.
    let mut draft = words_and_a_file();
    draft.edits = vec![SavedEdit { ix: 2, text: "an edit".into(), files: Vec::new() }];
    draft.open_edit = Some(2);
    scrollsave::write_chat_draft_in(state, &key(3), &draft).unwrap();
    ChatView::carry_draft("", 3, 24);
    assert_eq!(read(state, &key(24)), Some(words_and_a_file()), "the words and the file go, the edits do not");
    // Where there is nothing else, nothing goes and nothing is made.
    let only_an_edit = ChatDraft { edits: vec![SavedEdit { ix: 1, text: "an edit".into(), files: Vec::new() }], open_edit: Some(1), ..Default::default() };
    scrollsave::write_chat_draft_in(state, &key(5), &only_an_edit).unwrap();
    ChatView::carry_draft("", 5, 6);
    assert_eq!(read(state, &key(6)), None);
    assert_eq!(read(state, &key(5)), Some(only_an_edit), "and what it had stays where it is");
}

#[test]
fn nothing_is_made_where_there_was_nothing_to_carry() {
    let drafts = scrollsave::use_test_draft_dir("carry-nothing");
    let state = drafts.path();
    // A field that is empty is no file at all (an empty field clears its draft), so a switch of a Thread with nothing in its field makes no file.
    ChatView::carry_draft("", 3, 24);
    assert_eq!(read(state, &key(24)), None);
    assert_eq!(std::fs::read_dir(scrollsave::drafts_folder(state)).map_or(0, |files| files.count()), 0, "no file was made");
}

#[test]
fn the_drafts_of_other_panes_and_of_another_computer_stay_where_they_are() {
    let drafts = scrollsave::use_test_draft_dir("carry-others");
    let state = drafts.path();
    let far = |pane: u32| vec![format!("chat-pane:devbox:{pane}")];
    scrollsave::write_chat_draft_in(state, &key(3), &words_and_a_file()).unwrap();
    scrollsave::write_chat_draft_in(state, &key(4), &ChatDraft { text: "of another pane".into(), ..Default::default() }).unwrap();
    scrollsave::write_chat_draft_in(state, &far(3), &ChatDraft { text: "of the same pane of another computer".into(), ..Default::default() }).unwrap();
    ChatView::carry_draft("", 3, 24);
    assert_eq!(read(state, &key(24)), Some(words_and_a_file()));
    assert_eq!(read(state, &key(4)).map(|draft| draft.text), Some("of another pane".to_string()));
    assert_eq!(read(state, &far(3)).map(|draft| draft.text), Some("of the same pane of another computer".to_string()));
    assert_eq!(read(state, &far(24)), None, "a computer of its own has the drafts of its own");
    // The pane of that computer goes on to the next pane of it, and not to the one of this.
    ChatView::carry_draft("devbox", 3, 25);
    assert_eq!(read(state, &far(25)).map(|draft| draft.text), Some("of the same pane of another computer".to_string()));
    assert_eq!(read(state, &key(25)), None);
}

#[test]
fn where_no_drafts_are_kept_nothing_is_carried_and_nothing_fails() {
    // A test has no folder for drafts unless it asks for one (`scrollsave::draft_state_dir`).
    assert_eq!(scrollsave::draft_state_dir(), None);
    ChatView::carry_draft("", 3, 24);
}

/// The window of a Thread on a live session in pane `pane`, told by hand, in the folder `/w-carry`.
fn thread_in(cx: &mut TestAppContext, handle: AnyWindowHandle, session: &Session, pane: u32, id: &str) -> Entity<ChatView> {
    let info = PaneInfo {
        id: pane,
        pid: 1,
        cols: 80,
        rows: 24,
        scrollback: 100,
        process: "cursio".into(),
        cwd: None,
        title: None,
        exited: None,
        status: None,
        name: None,
        ports: Vec::new(),
        parent: None,
        children: Vec::new(),
        manager: false,
        tab: None,
    };
    let theme = Theme::new(Appearance::Dark);
    let id = id.to_string();
    cx.update_window(handle, |_, window, cx| {
        let terminal = cx.new(|cx| Terminal::attach(session, &info, theme.term, cx));
        // The stand-in session has no such pane on its server (see `chat_window`).
        session.unregister(pane);
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w-carry".into(), ready: true, session: Some(id) }], cx)
        });
        cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), true, window, cx))
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn what_the_thread_that_came_back_sent_is_not_there_to_be_carried_on_the_next_trip(cx: &mut TestAppContext) {
    let _drafts = scrollsave::use_test_draft_dir("carry-sent");
    let file = a_file("carried_notes.md");
    let (_guard, handle, _terminal, first) = chat_window(cx, true, Vec::new());
    // The Thread of pane 3 (at its session, which nothing has written) has words and a file in the field, and is let go of by a switch, which saves
    // the draft; the pane that takes its place is 24.
    cx.update_window(handle, |_, window, cx| {
        first.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&file), cx);
            view.type_text("look at this before you begin", window, cx);
        });
        first.read(cx).draft_save_now(cx);
    })
    .unwrap();
    ChatView::carry_draft("", 3, 24);

    // The Thread that comes back in pane 24 is in a session of its own, and has the words and the file. It sends them.
    let session = Session::connect(false).expect("a server inside the test");
    let second = thread_in(cx, handle, &session, 24, "s-carry-2");
    cx.update(|cx| {
        assert_eq!(second.read(cx).draft(cx), "look at this before you begin");
        assert_eq!(second.read(cx).attached(), [file.to_str().unwrap()]);
    });
    cx.update_window(handle, |_, window, cx| second.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.update(|cx| assert!(second.read(cx).draft(cx).is_empty() && second.read(cx).attached().is_empty(), "the words and the file went"));

    // It is switched again, and the Thread that comes back from that trip, in pane 31, has nothing to find.
    cx.update(|cx| second.read(cx).draft_save_now(cx));
    ChatView::carry_draft("", 24, 31);
    let third = thread_in(cx, handle, &session, 31, "s-carry-3");
    cx.update(|cx| {
        assert_eq!(third.read(cx).draft(cx), "", "what was sent does not come back");
        assert!(third.read(cx).attached().is_empty());
    });
    session.close();
}
