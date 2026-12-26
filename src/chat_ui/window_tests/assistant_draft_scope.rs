//! The words that the Thread of an assistant leaves on the disk are that assistant's, in that Project and in that conversation. The new server gives the numbers of the panes out again from the start, so the
//! pane that has the number of a pane that an assistant's Thread wrote under is, at the next start, very often the Thread of another assistant: a Thread that read what stood under the number of its pane
//! showed the words of the assistant that was there before, and then kept them under its own session. The Thread of an assistant keeps its words under keys that carry the assistant and the Project, and reads
//! by its session alone where it has one. No agent runs, and the folder of the drafts is the test's own.

use super::*;
use crate::chat::Event;
use crate::scrollsave::{self, ChatDraft};
use crate::session::Session;

const ADA: &str = "asst-ada:proj-home";
const BO: &str = "asst-bo:proj-home";

/// The Thread in pane `id`, made as the window makes it: `scope` is what the window said of whose work the pane is before the Thread was made (none for a Thread that is no assistant's), and the agent
/// has said which conversation it is (`session`), or has not. A Thread that `resumed` went back to the conversation.
fn thread_of(cx: &mut TestAppContext, handle: AnyWindowHandle, scope: Option<&str>, id: u32, session: Option<&str>, resumed: bool) -> Entity<ChatView> {
    with_reserved(cx, handle, scope, id, session, resumed, &[])
}

fn with_reserved(cx: &mut TestAppContext, handle: AnyWindowHandle, scope: Option<&str>, id: u32, session: Option<&str>, resumed: bool, reserved: &[&str]) -> Entity<ChatView> {
    let link = Session::connect(false).expect("a server inside the test");
    link.close();
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| {
        let terminal = cx.new(|cx| {
            let mut t = Terminal::spawn(&link, id, Some(PathBuf::from("/w-assistant-drafts")), None, 100, theme.term, cx);
            t.set_size(80, 24, 8.0, 16.0);
            t.set_draft_scope(scope.map(str::to_string));
            t.reserve_assistant_sessions(reserved.iter().map(|id| id.to_string()).collect());
            if let Some(session) = session.filter(|_| resumed) {
                t.resumes(session.to_string());
            }
            t.hears(&[Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w-assistant-drafts".into(), ready: true, session: session.map(str::to_string) }], cx);
            t
        });
        cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), true, window, cx))
    })
    .unwrap()
}

/// `words` are typed in the field of the Thread and kept, as they are a moment after a key.
fn says(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text(words, window, cx))).unwrap();
    cx.update(|cx| view.read(cx).draft_save_now(cx));
}

fn field(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

fn kept(drafts: &Path, key: &str) -> Option<String> {
    scrollsave::read_chat_draft_in(drafts, &[key.to_string()]).map(|draft| draft.text)
}

fn keep(drafts: &Path, key: &str, words: &str) {
    scrollsave::write_chat_draft_in(drafts, &[key.to_string()], &ChatDraft { text: words.into(), ..Default::default() }).unwrap();
}

#[gpui_kit::test]
fn the_thread_of_another_assistant_in_a_pane_that_has_the_number_ada_left_words_under_does_not_find_them_and_leaves_them_where_they_are(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("assistant-drafts-recycled");
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    // Ada's Thread has not been told by its agent which conversation it is: what it kept is under the number of its pane alone, and a message that waits for the agent is among it.
    let ada = thread_of(cx, handle, Some(ADA), 3, None, false);
    says(cx, handle, &ada, "ADA1724");
    let ada_keys = cx.update(|cx| ada.read(cx).draft_keys_all(cx));
    assert!(!ada_keys.is_empty() && ada_keys.iter().all(|key| key.contains(ADA)), "what Ada's Thread keeps is under keys that name her and her Project: {ada_keys:?}");
    // A window that comes up later gives the number 3 to Bo's Thread, which went back to its conversation, and the same number to a Thread of Bo's that has none yet.
    let bo = thread_of(cx, handle, Some(BO), 3, Some("bo-conversation"), true);
    assert_eq!(field(cx, &bo), "", "Bo's Thread has none of Ada's words");
    let fresh = thread_of(cx, handle, Some(BO), 3, None, false);
    assert_eq!(field(cx, &fresh), "", "nor has a Thread of Bo's that has not said which conversation it is");
    // What Bo's Thread keeps is Bo's, and Ada's words are where they were, for her.
    says(cx, handle, &bo, "BO1724");
    for key in &ada_keys {
        assert_eq!(kept(drafts.path(), key).as_deref(), Some("ADA1724"), "the words under {key} are Ada's still");
    }
    for key in cx.update(|cx| bo.read(cx).draft_keys_all(cx)) {
        assert_eq!(kept(drafts.path(), &key).as_deref(), Some("BO1724"), "and what Bo's Thread keeps under {key} is its own");
    }
    // The words of a Thread of the same assistant before it was scoped, left under the bare number, are not taken either; a Thread that is no assistant's has them as it always did.
    keep(drafts.path(), "chat-pane::6", "words under a bare number");
    let scoped = thread_of(cx, handle, Some(BO), 6, Some("bo-conversation-two"), true);
    assert_eq!(field(cx, &scoped), "", "the Thread of an assistant does not look under the bare number of its pane");
    let plain = thread_of(cx, handle, None, 6, Some("plain-conversation"), true);
    assert_eq!(field(cx, &plain), "words under a bare number", "a Thread that is no assistant's does");
    assert_eq!(kept(drafts.path(), "chat-pane::6").as_deref(), Some("words under a bare number"), "and nothing took them away");
}

#[gpui_kit::test]
fn the_words_of_an_assistants_thread_come_back_by_its_conversation_under_any_number_and_by_its_pane_before_it_has_one(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("assistant-drafts-own");
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    let ada = thread_of(cx, handle, Some(ADA), 4, Some("ada-conversation"), true);
    says(cx, handle, &ada, "words of Ada");
    // A restart gives the pane another number: the conversation is the name of the words.
    let again = thread_of(cx, handle, Some(ADA), 9, Some("ada-conversation"), true);
    assert_eq!(field(cx, &again), "words of Ada", "her Thread has its words under whatever number its pane has");
    // Another conversation of hers, in a pane of the number that the first one had, is another Thread: it has words of its own, and none of these.
    let other = thread_of(cx, handle, Some(ADA), 4, Some("ada-other"), true);
    assert_eq!(field(cx, &other), "", "a conversation is told from another of the same assistant by its session");
    // Before the agent has said which conversation it is, the number of the pane is all that names the Thread, and it is still enough for the Thread that wrote under it.
    let fresh = thread_of(cx, handle, Some(ADA), 5, None, false);
    says(cx, handle, &fresh, "typed before the conversation");
    let back = thread_of(cx, handle, Some(ADA), 5, None, false);
    assert_eq!(field(cx, &back), "typed before the conversation");
}

#[gpui_kit::test]
fn a_shared_session_key_proves_no_owner_of_a_draft_or_scheduled_message(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("assistant-drafts-upgrade");
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    let old = "chat-session::old-id";
    let original = thread_of(cx, handle, None, 2, Some("old-id"), true);
    cx.update_window(handle, |_, window, cx| original.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value("Scheduled before upgrade", window, cx));
        view.later_choose("in 2h", 1_800_000_000, window, cx).expect("scheduled");
        view.later_save_now(cx);
    })).unwrap();
    keep(drafts.path(), old, "Before upgrade");
    let keys = [old.to_string()];
    assert_eq!(crate::later_kept::read_in(drafts.path(), &keys).len(), 1);
    for (scope, pane) in [(Some(ADA), 5), (None, 6)] {
        let back = with_reserved(cx, handle, scope, pane, Some("old-id"), true, &["old-id"]);
        assert_eq!(field(cx, &back), "");
        cx.update(|cx| {
            assert!(back.read(cx).later_item().is_none());
            assert!(!back.read(cx).draft_keys_all(cx).contains(&keys[0]));
        });
        says(cx, handle, &back, "A new draft");
    }
    assert_eq!(kept(drafts.path(), old).as_deref(), Some("Before upgrade"));
    assert_eq!(crate::later_kept::read_in(drafts.path(), &keys)[0].words, "Scheduled before upgrade");
}

#[gpui_kit::test]
fn two_assistants_resuming_the_same_provider_id_keep_both_drafts_apart(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("assistant-drafts-session");
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    let ada = thread_of(cx, handle, Some(ADA), 3, Some("sess-1"), true);
    says(cx, handle, &ada, "Ada only");
    let bo = thread_of(cx, handle, Some(BO), 3, Some("sess-1"), true);
    assert_eq!(field(cx, &bo), "");
    says(cx, handle, &bo, "Bo only");
    for (scope, pane, words) in [(ADA, 9, "Ada only"), (BO, 6, "Bo only")] {
        let back = thread_of(cx, handle, Some(scope), pane, Some("sess-1"), true);
        assert_eq!(field(cx, &back), words);
    }
    assert_eq!(kept(drafts.path(), "chat-session::sess-1"), None);
}

#[gpui_kit::test]
fn the_words_and_the_messages_that_wait_kept_for_a_switch_of_an_assistants_thread_are_not_left_under_the_bare_number_of_its_pane(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("assistant-drafts-switch");
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    let ada = thread_of(cx, handle, Some(ADA), 3, Some("ada-conversation"), true);
    says(cx, handle, &ada, "half a thought");
    let waiting = vec![("a message that waits".to_string(), Vec::<String>::new())];
    let kept_for_the_switch = cx.update(|cx| ada.update(cx, |view, cx| view.keep_waiting_for_switch("", 3, Some("ada-conversation"), &waiting, cx)).is_ok());
    assert!(kept_for_the_switch, "the words and the message are kept");
    // The session key now carries its owner too. A switch must not leave the waiting message under the old shared key.
    assert_eq!(kept(drafts.path(), "chat-session::ada-conversation"), None);
    let keys = cx.update(|cx| ada.read(cx).draft_keys_all(cx));
    let session = keys.iter().find(|key| key.starts_with("chat-session:") && key.contains(ADA)).unwrap();
    let held = kept(drafts.path(), session).expect("the conversation has them");
    assert!(held.contains("a message that waits") && held.contains("half a thought"), "its Thread finds both where it looks: {held}");
    assert_eq!(kept(drafts.path(), "chat-pane::3"), None, "and nothing is under the bare number, where the Thread of another assistant, or of none, that is given it would find them");
}

#[gpui_kit::test]
fn a_thread_that_is_no_assistants_goes_on_reading_the_number_of_its_pane_before_its_session(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("assistant-drafts-plain");
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    keep(drafts.path(), "chat-pane::8", "words of the pane");
    keep(drafts.path(), "chat-session::plain-session", "words of the session");
    let plain = thread_of(cx, handle, None, 8, Some("plain-session"), true);
    assert_eq!(field(cx, &plain), "words of the pane", "the number of its pane is read first, as it was");
    let new = thread_of(cx, handle, None, 9, Some("plain-session"), true);
    assert_eq!(field(cx, &new), "words of the session", "and a pane with nothing under its number finds the session's");
}

#[gpui_kit::test]
fn recycled_assistant_pane_before_hello_cannot_take_a_named_threads_files(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("named-then-unnamed");
    let file = drafts.path().join("notes.txt");
    std::fs::write(&file, "local attachment").unwrap();
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    let first = thread_of(cx, handle, Some(ADA), 73, Some("history"), true);
    cx.update(|cx| first.update(cx, |view, cx| view.attach(&[file.clone()], cx)));
    says(cx, handle, &first, "review notes");
    let next = thread_of(cx, handle, Some(ADA), 73, None, false);
    assert!(field(cx, &next).is_empty());
    assert!(cx.update(|cx| next.read(cx).attached().is_empty()));
    says(cx, handle, &next, "new work");
    let later = thread_of(cx, handle, Some(ADA), 73, None, false);
    assert!(field(cx, &later).is_empty());
    let back = thread_of(cx, handle, Some(ADA), 21, Some("history"), true);
    assert_eq!(field(cx, &back), "review notes");
    assert_eq!(cx.update(|cx| back.read(cx).attached()), [file.to_str().unwrap().to_owned()]);
}

#[gpui_kit::test]
fn an_unreadable_session_survives_an_edit_and_the_replacement_reopens(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("recovery-across-edit");
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    let key = format!("chat-session::/{ADA}/repair");
    let path = scrollsave::draft_path(drafts.path(), &key);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let damaged = [255, 0, 10, 161];
    std::fs::write(&path, damaged).unwrap();
    let first = thread_of(cx, handle, Some(ADA), 42, Some("repair"), true);
    assert!(field(cx, &first).is_empty());
    says(cx, handle, &first, "after repair");
    assert_eq!(std::fs::read(path.with_extension("unreadable")).unwrap(), damaged);
    let next = thread_of(cx, handle, Some(ADA), 17, Some("repair"), true);
    assert_eq!(field(cx, &next), "after repair");
}
