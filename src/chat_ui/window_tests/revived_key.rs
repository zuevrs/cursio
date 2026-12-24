//! The words of a Thread that a restart made again were kept under the number its pane had in the window before (`Terminal::revive`, the key `chat-pane::OLD`). The window
//! moves them to the number the pane has now in ONE step, before any Thread is up (`ChatView::carry_drafts_of_a_restart`, called by `Workspace::restore`: `build258`, F7's other
//! way), and lets that number go, because the restart reuses the numbers, so the next new tab is given it, and a field that reads the key of its own number would show the words
//! of a Thread that is not its own (found by the walks of build254, F7: a letter typed and deleted in a Thread right after the window was opened again was in the field of the next
//! new tab). The Thread itself reads only its own keys: until `build258` it also looked once under the old number, and the Thread that came up before the pane that had that number
//! found the other pane's words (`restart_drafts_tests` pins the crossing).

use super::*;
use crate::scrollsave::{self, ChatDraft};

/// The Thread of the pane `id` as a restart makes it: made again from the pane `old` of the window before (`None`: a pane that is new), up in `session`.
fn thread_of(cx: &mut TestAppContext, handle: AnyWindowHandle, session: &Session, id: u32, old: Option<u32>, thread: &str) -> Entity<ChatView> {
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| {
        let terminal = cx.new(|cx| {
            let mut t = Terminal::spawn(session, id, Some(PathBuf::from("/w-revived-key")), None, 100, theme.term, cx);
            t.revive = old;
            t.set_size(80, 24, 8.0, 16.0);
            t.hears(
                &[Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w-revived-key".into(), ready: true, session: Some(thread.into()) }],
                cx,
            );
            t
        });
        cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), true, window, cx))
    })
    .unwrap()
}

fn under(drafts: &Path, key: &str) -> Option<String> {
    scrollsave::read_chat_draft_in(drafts, &[key.to_string()]).map(|draft| draft.text)
}

#[gpui_kit::test]
fn the_words_left_under_the_old_number_go_to_the_keys_of_the_pane_that_was_made_again_and_the_old_number_is_let_go_of(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("revived-key-adopted");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, Vec::new());
    // A current draft carries its agent and folder.
    let key = crate::chat_ui::draft_owner::test_key(drafts.path(), "chat-pane::31", "claude", "/w-revived-key");
    scrollsave::write_chat_draft_in(drafts.path(), &[key], &ChatDraft { text: "words from before the restart".into(), ..Default::default() }).unwrap();
    let session = Session::connect(false).expect("a server inside the test");
    session.close();

    // Mended to the new fact (`build258`): the window moves the words when it restores the layout, the Thread no longer looks under the old number itself.
    ChatView::carry_drafts_of_a_restart("", &[(31, 19)]);
    let revived = thread_of(cx, handle, &session, 19, Some(31), "revived-a");
    cx.update(|cx| assert_eq!(revived.read(cx).draft(cx), "words from before the restart", "the Thread that was made again has its words back"));
    assert_eq!(under(drafts.path(), "chat-pane::19").as_deref(), Some("words from before the restart"), "they are kept under the pane's own number now");
    assert_eq!(under(drafts.path(), "chat-pane::31"), None, "and the number that the pane had is let go of: a pane that is given it later is another Thread");

    // The next new tab is given that number: its field is empty.
    let fresh = thread_of(cx, handle, &session, 31, None, "fresh-a");
    cx.update(|cx| assert_eq!(fresh.read(cx).draft(cx), "", "a new tab does not start with the words of a Thread that was made again"));
}

#[gpui_kit::test]
fn a_letter_typed_in_the_thread_that_was_made_again_is_not_written_under_the_old_number(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("revived-key-typed");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, Vec::new());
    let session = Session::connect(false).expect("a server inside the test");
    session.close();

    let revived = thread_of(cx, handle, &session, 19, Some(31), "revived-b");
    cx.update_window(handle, |_, window, cx| {
        revived.update(cx, |view, cx| {
            view.type_text("x", window, cx);
            assert_eq!(view.draft(cx), "x");
            // What the field holds is saved (the 300 ms wait of the field is not the matter here), and the letter is deleted a moment later: the delete is saved too,
            // but only by the keys that it was written under.
            view.draft_save_now(cx);
        });
    })
    .unwrap();
    assert_eq!(under(drafts.path(), "chat-pane::19").as_deref(), Some("x"), "the letter is kept under the pane's own number");
    assert_eq!(under(drafts.path(), "chat-pane::31"), None, "and not under the number that the pane had before the restart");

    // The window opens the next new tab with that number before the delete is saved: its field is empty.
    let fresh = thread_of(cx, handle, &session, 31, None, "fresh-b");
    cx.update(|cx| assert_eq!(fresh.read(cx).draft(cx), "", "the letter that was typed in another Thread is not in the field of the new tab"));
}

#[gpui_kit::test]
fn a_pane_that_was_made_again_under_its_own_number_keeps_its_words_where_they_are(cx: &mut TestAppContext) {
    // A restart that gives a pane the number it had has one key for both: it is the pane's own, and it is read and kept as it always was.
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("revived-key-same");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, Vec::new());
    // A current draft carries its agent and folder.
    let key = crate::chat_ui::draft_owner::test_key(drafts.path(), "chat-pane::19", "claude", "/w-revived-key");
    scrollsave::write_chat_draft_in(drafts.path(), &[key], &ChatDraft { text: "words under the same number".into(), ..Default::default() }).unwrap();
    let session = Session::connect(false).expect("a server inside the test");
    session.close();

    let revived = thread_of(cx, handle, &session, 19, Some(19), "revived-c");
    cx.update(|cx| assert_eq!(revived.read(cx).draft(cx), "words under the same number"));
    assert_eq!(under(drafts.path(), "chat-pane::19").as_deref(), Some("words under the same number"), "the key of its own number is not let go of");
}
