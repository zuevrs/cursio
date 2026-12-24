//! The words of a Thread that is on a Computer are kept for that Computer. Every server numbers its panes from 1, so pane 7 of a Computer and pane 7 of this Mac are two Threads, and
//! a Thread is made, and reads its words, before the window can tell it which Computer it is on (`Workspace::chat_changed_with` says so after `ChatView::new`): the Computer is the one
//! whose server holds the pane, known from the first read. A Thread of a Computer that read under this Mac's keys showed the words of this Mac's pane of the same number in its own
//! field, and went on writing and letting go under them: sending in it, or closing its tab, took away what was half written here.

use super::*;
use crate::scrollsave::{self, ChatDraft};

/// The Thread of pane `id` in the session `thread`, on `computer` (`None`: this Mac), as the window makes it: the Thread is made first, and the window says where it is after, which
/// is `told` (a Thread that nobody tells is one that is read before the window has).
fn thread_on(cx: &mut TestAppContext, handle: AnyWindowHandle, computer: Option<&str>, id: u32, thread: &str, told: bool) -> Entity<ChatView> {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    if let Some(computer) = computer {
        session.set_machine_for_test(computer);
    }
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| {
        let terminal = cx.new(|cx| {
            let mut t = Terminal::spawn(&session, id, Some(PathBuf::from("/w-computer-words")), None, 100, theme.term, cx);
            t.set_size(80, 24, 8.0, 16.0);
            t.hears(&[Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w-computer-words".into(), ready: true, session: Some(thread.into()) }], cx);
            t
        });
        let view = cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), computer.is_none(), window, cx));
        if told {
            view.update(cx, |view, cx| view.set_machine(computer.map(str::to_string), cx));
        }
        view
    })
    .unwrap()
}

fn kept(drafts: &Path, key: &str) -> Option<String> {
    scrollsave::read_chat_draft_in(drafts, &[key.to_string()]).map(|draft| draft.text)
}

fn keep(drafts: &Path, key: &str, words: &str) {
    // Current files carry ownership. An unmarked file is a legacy draft.
    let own = crate::chat_ui::draft_owner::test_key(drafts, key, "claude", "/w-computer-words");
    scrollsave::write_chat_draft_in(drafts, &[own], &ChatDraft { text: words.into(), ..Default::default() }).unwrap();
}

#[gpui_kit::test]
fn the_thread_of_a_computer_does_not_start_with_the_words_of_the_pane_of_this_mac_that_has_its_number(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-words-read");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, Vec::new());
    keep(drafts.path(), "chat-pane::7", "words of pane 7 of this Mac");

    // Not told where it is: the first read is the Computer's already.
    let alone = thread_on(cx, handle, Some("devbox"), 7, "dev-a", false);
    cx.update(|cx| assert_eq!(alone.read(cx).draft(cx), "", "pane 7 of devbox is not pane 7 of this Mac"));
    // And told after, as the window does: what it read stands, and the words of this Mac's pane did not come in with the telling.
    let told = thread_on(cx, handle, Some("devbox"), 7, "dev-b", true);
    cx.update(|cx| assert_eq!(told.read(cx).draft(cx), ""));
    assert_eq!(kept(drafts.path(), "chat-pane::7").as_deref(), Some("words of pane 7 of this Mac"), "and the words of this Mac's pane are where they were");

    // This Mac's own Thread of that number still has them.
    let here = thread_on(cx, handle, None, 7, "mac-a", false);
    cx.update(|cx| assert_eq!(here.read(cx).draft(cx), "words of pane 7 of this Mac"));
}

#[gpui_kit::test]
fn what_the_thread_of_a_computer_writes_and_lets_go_of_is_kept_under_the_computer_and_never_under_this_mac(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-words-write");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, Vec::new());
    keep(drafts.path(), "chat-pane::7", "words of pane 7 of this Mac");

    let there = thread_on(cx, handle, Some("devbox"), 7, "dev-c", true);
    cx.update_window(handle, |_, window, cx| {
        there.update(cx, |view, cx| {
            view.type_text("words of devbox", window, cx);
            view.draft_save_now(cx);
        });
    })
    .unwrap();
    assert_eq!(kept(drafts.path(), "chat-pane:devbox:7").as_deref(), Some("words of devbox"), "kept under the Computer's pane");
    assert_eq!(kept(drafts.path(), "chat-session:devbox:dev-c").as_deref(), Some("words of devbox"), "and under its session there");
    assert_eq!(kept(drafts.path(), "chat-pane::7").as_deref(), Some("words of pane 7 of this Mac"), "nothing of it went to the pane of this Mac");

    // Closing the tab lets go of the number of the pane, and sending lets go of every key it has: this Mac's pane 7 is neither.
    cx.update(|cx| there.read(cx).draft_forget_pane_number(cx));
    assert_eq!(kept(drafts.path(), "chat-pane:devbox:7"), None);
    assert_eq!(kept(drafts.path(), "chat-session:devbox:dev-c").as_deref(), Some("words of devbox"), "the session's words stay for a tab that is brought back");
    assert_eq!(kept(drafts.path(), "chat-pane::7").as_deref(), Some("words of pane 7 of this Mac"), "the words of this Mac's pane are not let go of with the Computer's tab");
    cx.update(|cx| there.read(cx).draft_forget(cx));
    assert_eq!(kept(drafts.path(), "chat-session:devbox:dev-c"), None);
    assert_eq!(kept(drafts.path(), "chat-pane::7").as_deref(), Some("words of pane 7 of this Mac"), "nor with what is sent");
}

#[gpui_kit::test]
fn a_thread_of_a_computer_has_its_own_words_at_once_and_a_thread_of_another_computer_with_the_same_numbers_has_none_of_them(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-words-own");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, Vec::new());
    keep(drafts.path(), "chat-pane:devbox:7", "words of devbox");
    keep(drafts.path(), "chat-session:devbox:same-session", "words of devbox");

    // The Thread has its words in the frame it is made in, before anything is told of it.
    let devbox = thread_on(cx, handle, Some("devbox"), 7, "same-session", false);
    cx.update(|cx| assert_eq!(devbox.read(cx).draft(cx), "words of devbox"));
    // The same pane number and the same session id on another Computer are another Thread.
    let attic = thread_on(cx, handle, Some("attic"), 7, "same-session", false);
    cx.update(|cx| assert_eq!(attic.read(cx).draft(cx), "", "pane 7 and that session, on another Computer, have none of devbox's words"));
    // And on this Mac.
    let here = thread_on(cx, handle, None, 7, "same-session", false);
    cx.update(|cx| assert_eq!(here.read(cx).draft(cx), "", "nor has this Mac's"));
    assert_eq!(kept(drafts.path(), "chat-pane:devbox:7").as_deref(), Some("words of devbox"), "and none of them took devbox's words away");
}

#[gpui_kit::test]
fn the_words_half_written_in_the_thread_of_a_computer_are_there_when_its_link_is_back_and_when_its_session_is_not(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-words-return-link");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, Vec::new());
    let there = thread_on(cx, handle, Some("devbox"), 7, "dev-e", true);
    cx.update_window(handle, |_, window, cx| there.update(cx, |view, cx| view.type_text("half a thought", window, cx))).unwrap();
    let terminal = cx.update(|cx| there.read(cx).terminal.clone());

    // The link breaks and is mended: the field is the person's, and it is as it was.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_server_in_test(vec![crate::session::Incoming::Reconnecting], cx)));
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_server_in_test(vec![crate::session::Incoming::Reconnected], cx)));
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(there.read(cx).draft(cx), "half a thought"));

    // The program tells its conversation again and says that the session is not there: the words are still in the field and are kept where they were kept.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Reset,
                    Event::Hello { who: "Claude".into(), cwd: "/w-computer-words".into(), ready: true, session: Some("dev-e".into()) },
                    Event::Resumed { loaded: false, told: 0 },
                ],
                cx,
            )
        })
    });
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(there.read(cx).draft(cx), "half a thought", "a session that is not there does not take the words out of the field");
        there.read(cx).draft_save_now(cx);
    });
    assert_eq!(kept(drafts.path(), "chat-pane:devbox:7").as_deref(), Some("half a thought"));
    assert_eq!(kept(drafts.path(), "chat-session:devbox:dev-e").as_deref(), Some("half a thought"));
}
