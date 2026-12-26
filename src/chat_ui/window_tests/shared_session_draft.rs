//! Two Threads of one session. A session is resumed in a second pane while the first still lives, and both keep their words under the key of the session (`chat-session:...`) as well as under
//! the number of their pane: the key is one place, and the Thread that wrote it last had it. A start read it first in both, so that of two drafts, A and then B, both were B. Each Thread now reads
//! the words that it wrote under the number of its own pane before the session's, and a Thread that has none of its own (a pane that is new) still finds the session's. A restart moves the words
//! under the old numbers to the new ones before any Thread is up (`ChatView::carry_drafts_of_a_restart`), as these tests do. No agent runs, and the folder of the drafts is the test's own.

use super::*;
use crate::chat::Event;
use crate::scrollsave::{self, ChatDraft};
use crate::session::Session;

/// The Thread in pane `id` of the session `session` on this Mac, made as a window that opens makes it. It went back to the session (`resumed`), or began it.
fn thread_in(cx: &mut TestAppContext, handle: AnyWindowHandle, id: u32, session: &str, resumed: bool) -> Entity<ChatView> {
    thread_named(cx, handle, id, session, resumed, "Claude")
}

fn thread_named(cx: &mut TestAppContext, handle: AnyWindowHandle, id: u32, session: &str, resumed: bool, agent: &str) -> Entity<ChatView> {
    let link = Session::connect(false).expect("a server inside the test");
    link.close();
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| {
        let terminal = cx.new(|cx| {
            let mut t = Terminal::spawn(&link, id, Some(PathBuf::from("/w-shared-session")), None, 100, theme.term, cx);
            t.set_size(80, 24, 8.0, 16.0);
            if resumed {
                t.resumes(session.to_string());
            }
            t.hears(&[Event::Reset, Event::Hello { who: agent.into(), cwd: "/w-shared-session".into(), ready: true, session: Some(session.into()) }], cx);
            t
        });
        cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), true, window, cx))
    })
    .unwrap()
}

fn file_in(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, name).unwrap();
    path
}

/// The Thread has `words` in its field and `file` beside them, and keeps them as it does a moment after a key.
fn written(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str, file: &Path) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(&[file.to_path_buf()], cx);
            view.type_text(words, window, cx);
        });
    })
    .unwrap();
    cx.update(|cx| view.read(cx).draft_save_now(cx));
}

/// What the field of the Thread holds and what goes along with it.
fn held(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (String, Vec<String>) {
    cx.update(|cx| (view.read(cx).draft(cx), view.read(cx).attached()))
}

#[gpui_kit::test]
fn an_unclaimed_draft_offers_local_recovery_without_copying_or_erasing_words(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("local-only-recovery");
    let keys = ["chat-session::s1".to_string(), "chat-pane::3".to_string()];
    let draft = ChatDraft { text: "private earlier words".to_string(), ..Default::default() };
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &draft).unwrap();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let boxes = super::live_waits::drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("chat-recovery-show") && boxes.contains_key("chat-recovery-dismiss"));
    assert!(cx.update(|cx| super::notes(&terminal, cx)).iter().all(|note| !note.contains(&draft.text)));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-recovery-dismiss")).unwrap();
    let after = super::live_waits::drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!after.contains_key("chat-recovery-show"));
    assert_eq!(held(cx, &view), (String::new(), vec![]));
    for key in keys {
        assert_eq!(scrollsave::read_chat_draft_in(drafts.path(), &[key]).unwrap().text, draft.text);
    }
}

#[gpui_kit::test]
fn two_agents_reusing_a_pane_and_session_keep_their_own_text_and_file(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("two-agents-one-id");
    let dir = crate::testkit::scratch::fresh("two-agents-one-id-files");
    let (a, b) = (file_in(&dir, "one.txt"), file_in(&dir, "two.txt"));
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    let first = thread_in(cx, handle, 61, "same", true);
    written(cx, handle, &first, "first", &a);
    drop(first);
    let second = thread_named(cx, handle, 61, "same", true, "Codex");
    assert_eq!(held(cx, &second), (String::new(), vec![]));
    written(cx, handle, &second, "second", &b);
    drop(second);
    let first = thread_in(cx, handle, 61, "same", true);
    assert_eq!(held(cx, &first), ("first".to_string(), vec![a.to_str().unwrap().to_string()]));
    let second = thread_named(cx, handle, 61, "same", true, "Codex");
    assert_eq!(held(cx, &second), ("second".to_string(), vec![b.to_str().unwrap().to_string()]));
}

/// Two Threads of one session, A in pane 61 and B in pane 62, each with its own words and its own file; B wrote first and A last (the older window is the one that closes last, and what it holds
/// is written once more as it ends). Then a restart: the numbers 61 and 62 become 71 and 72 before any Thread is up, and the Threads come up in the order that `b_first` says. What each Thread
/// holds after it, A's first, and the paths of the two files.
fn after_a_restart(cx: &mut TestAppContext, label: &str, resumed: bool, b_first: bool) -> ((String, Vec<String>), (String, Vec<String>), [String; 2]) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
    let dir = crate::testkit::scratch::fresh(&format!("{label}-files"));
    let (a_file, b_file) = (file_in(&dir, "a.txt"), file_in(&dir, "b.txt"));
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    let (a, b) = (thread_in(cx, handle, 61, "shared", resumed), thread_in(cx, handle, 62, "shared", resumed));
    written(cx, handle, &b, "words of B", &b_file);
    written(cx, handle, &a, "words of A", &a_file);
    cx.update(|cx| a.update(cx, |view, cx| view.keep_draft(cx)));
    cx.run_until_parked();
    ChatView::carry_drafts_of_a_restart("", &[(61, 71), (62, 72)]);
    let order = if b_first { [72, 71] } else { [71, 72] };
    let (mut a_again, mut b_again) = (None, None);
    for pane in order {
        let view = thread_in(cx, handle, pane, "shared", resumed);
        if pane == 71 {
            a_again = Some(view);
        } else {
            b_again = Some(view);
        }
    }
    let (a_again, b_again) = (a_again.unwrap(), b_again.unwrap());
    (held(cx, &a_again), held(cx, &b_again), [a_file, b_file].map(|file| file.to_str().unwrap().to_string()))
}

#[gpui_kit::test]
fn two_threads_that_went_back_to_one_session_each_find_their_own_words_and_file_at_the_next_start_when_the_older_comes_up_first(cx: &mut TestAppContext) {
    let (a, b, files) = after_a_restart(cx, "shared-session-a-first", true, false);
    assert_eq!(a, ("words of A".to_string(), vec![files[0].clone()]), "the older Thread has its own words and its own file");
    assert_eq!(b, ("words of B".to_string(), vec![files[1].clone()]), "and the other has its own, not the older's");
}

#[gpui_kit::test]
fn two_threads_that_went_back_to_one_session_each_find_their_own_words_and_file_at_the_next_start_when_the_newer_comes_up_first(cx: &mut TestAppContext) {
    let (a, b, files) = after_a_restart(cx, "shared-session-b-first", true, true);
    assert_eq!(a, ("words of A".to_string(), vec![files[0].clone()]), "the older Thread has its own words and its own file");
    assert_eq!(b, ("words of B".to_string(), vec![files[1].clone()]), "and the other has its own, not the older's");
}

#[gpui_kit::test]
fn two_threads_that_began_one_session_with_the_same_id_keep_their_own_words_as_they_did(cx: &mut TestAppContext) {
    let (a, b, files) = after_a_restart(cx, "shared-session-began", false, false);
    assert_eq!(a, ("words of A".to_string(), vec![files[0].clone()]));
    assert_eq!(b, ("words of B".to_string(), vec![files[1].clone()]));
}

/// The tab of the older Thread is closed while the other stays: what `Workspace::drop_pane` does with the draft of a Thread is to write it once more and let go of the number of its pane. Its
/// words and its file stay under the session, where a pane that takes the session up finds them, and the Thread that stays has its own under its own number, at the next start as well.
#[gpui_kit::test]
fn when_the_older_of_two_threads_of_one_session_is_closed_its_words_and_file_wait_for_the_session_and_the_other_keeps_its_own(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("shared-session-older-closes");
    let dir = crate::testkit::scratch::fresh("shared-session-older-closes-files");
    let (a_file, b_file) = (file_in(&dir, "a.txt"), file_in(&dir, "b.txt"));
    let (a_path, b_path) = (a_file.to_str().unwrap().to_string(), b_file.to_str().unwrap().to_string());
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    let (a, b) = (thread_in(cx, handle, 61, "shared", true), thread_in(cx, handle, 62, "shared", true));
    written(cx, handle, &b, "words of B", &b_file);
    written(cx, handle, &a, "words of A", &a_file);
    cx.update(|cx| {
        a.read(cx).draft_save_now(cx);
        a.read(cx).draft_forget_pane_number(cx);
    });
    let read = |key: &str| scrollsave::read_chat_draft_in(drafts.path(), &[key.to_string()]).map(|draft| (draft.text, draft.files));
    assert_eq!(read("chat-pane::61"), None, "the number of a pane that is gone is nobody's");
    assert_eq!(read("chat-session::shared"), Some(("words of A".to_string(), vec![a_path.clone()])), "what the older Thread wrote stays for the session");
    assert_eq!(read("chat-pane::62"), Some(("words of B".to_string(), vec![b_path.clone()])), "the other Thread has its own under its own number");
    // A pane that takes the session up finds what the closed tab had, files and all.
    let new = thread_in(cx, handle, 63, "shared", true);
    assert_eq!(held(cx, &new), ("words of A".to_string(), vec![a_path]));
    // And the Thread that stayed has its own words at the next start, not the session's.
    ChatView::carry_drafts_of_a_restart("", &[(62, 72)]);
    let again = thread_in(cx, handle, 72, "shared", true);
    assert_eq!(held(cx, &again), ("words of B".to_string(), vec![b_path]));
}

#[gpui_kit::test]
fn a_new_pane_has_the_words_that_were_kept_for_the_session_and_a_pane_with_words_under_its_own_number_has_those(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("shared-session-new-pane");
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    // Current files carry an owner. Unmarked files cannot be restored automatically.
    let keep = |key: &str, words: &str| {
        let own = crate::chat_ui::draft_owner::test_key(drafts.path(), key, "claude", "/w-shared-session");
        scrollsave::write_chat_draft_in(drafts.path(), &[own], &ChatDraft { text: words.into(), ..Default::default() }).unwrap();
    };
    keep("chat-session::shared", "words of the session");
    // A pane that is new, with no words under its number, finds the words of the session: the draft goes on to the pane that takes the session up.
    let new = thread_in(cx, handle, 63, "shared", true);
    assert_eq!(held(cx, &new).0, "words of the session");
    // A pane that has words under its own number reads those, and the session's stay where they are for the next that has none.
    keep("chat-pane::64", "words of its own");
    let own = thread_in(cx, handle, 64, "shared", true);
    assert_eq!(held(cx, &own).0, "words of its own");
    let session = scrollsave::read_chat_draft_in(drafts.path(), &["chat-session::shared".to_string()]);
    assert_eq!(session.map(|draft| draft.text).as_deref(), Some("words of the session"), "reading them took none of them away");
}

#[gpui_kit::test]
fn same_project_and_pane_with_a_new_conversation_cannot_restore_or_clear_the_previous_files(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("same-project-new-session");
    let file = file_in(drafts.path(), "pending.txt");
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    let first = thread_in(cx, handle, 79, "history", true);
    written(cx, handle, &first, "unfinished", &file);
    ChatView::carry_drafts_of_a_restart("", &[(79, 14)]);
    let fresh = thread_in(cx, handle, 14, "different", false);
    assert_eq!(held(cx, &fresh), (String::new(), Vec::new()));
    cx.update(|cx| fresh.read(cx).draft_forget(cx));
    let back = thread_in(cx, handle, 14, "history", true);
    assert_eq!(held(cx, &back), ("unfinished".into(), vec![file.to_string_lossy().into_owned()]));
}
