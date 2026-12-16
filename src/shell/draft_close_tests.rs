//! What the fields of a window's Threads and prompt bars hold when the window is closed. A field writes its words at a pause in the typing, and the pause goes with the field: the red button and
//! Close Window take the panes away, so the words that were typed in the last moments are written before the window goes (`Shell::closing`, `Workspace::keep_drafts`). A field whose words are written
//! already, and a window that nothing was typed in, are closed as they were.

use super::no_server_close_tests::{Opened, close, opened};
use super::*;
use crate::chat::Event;
use crate::chat_ui::ChatView;
use crate::scrollsave::{self, ChatDraft};
use crate::workspace::prompt_bar::PromptBar;
use gpui_kit::TestAppContext;

/// What a Thread of the conversation `session` has been told.
fn thread_events(session: &str) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w-window-close".into(), ready: true, session: Some(session.into()) }]
}

/// A Thread (pane 91) and a shell pane with its prompt bar open (pane 92) in the window.
fn fields(cx: &mut TestAppContext, o: &Opened, session: &str) -> (Entity<ChatView>, Entity<PromptBar>) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.fields_for_test(91, 92, &thread_events(session), window, cx))))
        .expect("the window is open")
}

/// Words typed into each as a keystroke leaves them: the pause in the typing is running, and nothing is written until it is over.
fn type_into(cx: &mut TestAppContext, o: &Opened, chat: &Entity<ChatView>, bar: &Entity<PromptBar>, words: (&str, &str)) {
    o.handle
        .update(cx, |_, window, cx| {
            chat.update(cx, |chat, cx| chat.typed_apart(words.0, window, cx));
            bar.update(cx, |bar, cx| bar.typed_apart(words.1, window, cx));
        })
        .expect("the window is open");
}

fn thread_words(cx: &mut TestAppContext, drafts: &std::path::Path, chat: &Entity<ChatView>) -> Option<String> {
    let keys = cx.update(|cx| chat.read(cx).draft_keys_all(cx));
    scrollsave::read_chat_draft_in(drafts, &keys).map(|draft| draft.text)
}

fn bar_words(drafts: &std::path::Path) -> Option<String> {
    scrollsave::read_draft_in(drafts, &["prompt-pane:92".to_string()])
}

#[gpui_kit::test]
fn closing_the_window_writes_the_words_that_a_pause_in_the_typing_has_not_written_yet(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("window-close-drafts");
    let o = opened(cx);
    let (chat, bar) = fields(cx, &o, "s-window-close");
    type_into(cx, &o, &chat, &bar, ("the last words of a Thread", "git sta"));
    assert_eq!(thread_words(cx, drafts.path(), &chat), None, "the pause is not over: nothing is written while it runs");
    assert_eq!(bar_words(drafts.path()), None);
    assert!(close(cx, &o), "a window that has nothing to ask closes");
    assert_eq!(thread_words(cx, drafts.path(), &chat).as_deref(), Some("the last words of a Thread"), "the words of the Thread are on the disk for the next window");
    assert_eq!(bar_words(drafts.path()).as_deref(), Some("git sta"), "and so are those of the prompt bar");
}

#[gpui_kit::test]
fn closing_a_window_whose_fields_wrote_their_words_leaves_the_drafts_as_they_are(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("window-close-written");
    let o = opened(cx);
    let (chat, bar) = fields(cx, &o, "s-window-written");
    type_into(cx, &o, &chat, &bar, ("words that a pause wrote", "make"));
    cx.executor().advance_clock(std::time::Duration::from_secs(5));
    cx.run_until_parked();
    assert_eq!(thread_words(cx, drafts.path(), &chat).as_deref(), Some("words that a pause wrote"), "the pause wrote the words of the Thread");
    assert_eq!(bar_words(drafts.path()).as_deref(), Some("make"), "and those of the bar");
    // What stands on the disk now is not for a field with no pause waiting to write over.
    let keys = cx.update(|cx| chat.read(cx).draft_keys_all(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "words that came after".into(), ..Default::default() }).unwrap();
    scrollsave::write_draft_in(drafts.path(), &["prompt-pane:92".to_string()], "words that came after, in the bar").unwrap();
    assert!(close(cx, &o));
    assert_eq!(thread_words(cx, drafts.path(), &chat).as_deref(), Some("words that came after"));
    assert_eq!(bar_words(drafts.path()).as_deref(), Some("words that came after, in the bar"));
}

#[gpui_kit::test]
fn closing_a_window_that_nothing_was_typed_in_makes_no_draft(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("window-close-nothing");
    let o = opened(cx);
    let (chat, _bar) = fields(cx, &o, "s-window-nothing");
    assert!(close(cx, &o));
    assert_eq!(thread_words(cx, drafts.path(), &chat), None);
    assert_eq!(bar_words(drafts.path()), None);
    assert!(!scrollsave::drafts_folder(drafts.path()).exists(), "no folder of drafts was made for it");
}
