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
            t.hears(&[Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w-shared-session".into(), ready: true, session: Some(session.into()) }], cx);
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

#[gpui_kit::test]
fn a_new_pane_has_the_words_that_were_kept_for_the_session_and_a_pane_with_words_under_its_own_number_has_those(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("shared-session-new-pane");
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    let keep = |key: &str, words: &str| scrollsave::write_chat_draft_in(drafts.path(), &[key.to_string()], &ChatDraft { text: words.into(), ..Default::default() }).unwrap();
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
