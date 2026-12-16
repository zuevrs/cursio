//! A draft that is put aside with Control-S, or that stood in the field when a queued message was taken back to be changed, is saved in front of the words of the field (`ChatView::draft_now`). A window
//! that opens again finds the two in the field as one when their files are no more than a message carries, and finds the draft aside again, whole, when they are more, with the field holding what was
//! its own (`chat_ui::draft_front`): no file is let go of for want of room, and a message that is sent carries none of the files of the draft. No agent runs, and the folder of the drafts is the test's own.

use super::draft_stash::{field, in_the_field, key, thread_of, write};
use super::edit_and_revert::drawn_at;
use super::menus_and_slash::write_and_send;
use super::*;
use crate::chat::{Event, Input};
use crate::scrollsave::{self, ChatDraft};

/// The paths of `files`, as the program is told them.
fn paths(files: &[PathBuf]) -> Vec<String> {
    files.iter().map(|file| file.to_str().unwrap().to_string()).collect()
}

/// `count` names that begin with `prefix`: `a1.txt`, `a2.txt` and so on.
fn named(prefix: &str, count: usize) -> Vec<String> {
    (1..=count).map(|n| format!("{prefix}{n}.txt")).collect()
}

fn files_in(dir: &Path, names: &[String]) -> Vec<PathBuf> {
    names
        .iter()
        .map(|name| {
            let path = dir.join(name);
            std::fs::write(&path, name).unwrap();
            path
        })
        .collect()
}

/// The files go along with what stands in the field now, as a person's drop or pick puts them there.
fn attach(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, files: &[PathBuf]) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(files, cx))).unwrap();
}

/// The words in the slot, none where nothing is put aside.
fn aside(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).stash.as_ref().map(|stash| stash.text.clone()))
}

/// The paths of the files in the slot.
fn aside_files(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).stash.as_ref().map(|stash| stash.files.iter().map(|file| file.path.clone()).collect()).unwrap_or_default())
}

/// The paths of the files that go along with what stands in the field.
fn attached(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).attached())
}

/// A window that comes after this one reads the saved draft: the field is new, and the slot is not saved, only the draft is.
fn restart(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.stash = None;
            view.files.clear();
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
}

/// What the Thread saves now, and a window that opens after it.
fn save_and_restart(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    restart(cx, handle, view);
}

/// The draft is aside with `mine`, and a reply with `reply` stands in the field: the two as a window that closes saves them.
fn a_draft_aside_and_a_reply(
    cx: &mut TestAppContext,
    label: &str,
    mine: usize,
) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Vec<PathBuf>, Vec<PathBuf>) {
    let dir = crate::testkit::scratch::fresh(label);
    let draft = files_in(&dir, &named("a", mine));
    let reply = files_in(&dir, &["b.txt".to_string()]);
    let (guard, handle, view) = in_the_field(cx, "Codex");
    attach(cx, handle, &view, &draft);
    write(cx, handle, &view, "the draft");
    key(cx, handle, "ctrl-s");
    attach(cx, handle, &view, &reply);
    write(cx, handle, &view, "the reply");
    (guard, handle, view, draft, reply)
}

#[gpui_kit::test]
fn a_draft_aside_with_as_many_files_as_a_message_carries_comes_back_aside_and_the_reply_keeps_its_own_file(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-apart-full");
    let (_guard, handle, view, draft, reply) = a_draft_aside_and_a_reply(cx, "draft-apart-full-files", MOST_FILES);
    save_and_restart(cx, handle, &view);
    assert_eq!(field(cx, &view), "the reply", "the field has its own words");
    assert_eq!(attached(cx, &view), paths(&reply), "and its own file, and none of the draft's");
    assert_eq!(aside(cx, &view).as_deref(), Some("the draft"), "the draft is aside again, whole");
    assert_eq!(aside_files(cx, &view), paths(&draft), "with every file of it");
    // A second start finds what the first found: what comes back aside is saved as what was aside.
    save_and_restart(cx, handle, &view);
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view).as_deref()), ("the reply", Some("the draft")), "the same words in the same places");
    assert_eq!((attached(cx, &view), aside_files(cx, &view)), (paths(&reply), paths(&draft)), "and the same files");
    // The reply goes with its file alone, and the draft comes back into the field with all of its files.
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "the reply", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), [Input::Say { text: "the reply".into(), files: paths(&reply) }], "a message that is sent carries none of the files of the draft");
    assert_eq!((field(cx, &view).as_str(), aside(cx, &view)), ("the draft", None), "the draft is in the field when the reply is gone");
    assert_eq!(attached(cx, &view), paths(&draft), "with the files that it has");
}

#[gpui_kit::test]
fn a_draft_aside_and_a_reply_that_a_message_carries_together_come_back_into_the_field_as_one(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-apart-fits");
    let (_guard, handle, view, draft, reply) = a_draft_aside_and_a_reply(cx, "draft-apart-fits-files", MOST_FILES - 1);
    save_and_restart(cx, handle, &view);
    assert_eq!(field(cx, &view), "the draft\n\nthe reply", "the words of both, the draft first");
    assert_eq!(attached(cx, &view), paths(&[draft, reply].concat()), "the files of both, the draft's first, as many as a message carries");
    assert_eq!(aside(cx, &view), None, "nothing is aside");
}

/// A turn at work and three follow-ups that wait behind it, the second of them with `second` going along.
fn three_wait(second: &[PathBuf]) -> Vec<Event> {
    let user = |text: &str, queued: bool, files: Vec<String>| Event::User { text: text.into(), queued, files };
    vec![
        user("Running turn", false, Vec::new()),
        Event::Working { doing: Some("Inspecting".into()), secs: 3 },
        user("one", true, Vec::new()),
        user("two", true, paths(second)),
        user("three", true, Vec::new()),
    ]
}

#[gpui_kit::test]
fn a_draft_that_stood_in_the_field_while_a_queued_message_was_changed_comes_back_aside_when_the_files_of_both_are_too_many(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-apart-queued");
    let dir = crate::testkit::scratch::fresh("draft-apart-queued-files");
    let draft = files_in(&dir, &named("a", MOST_FILES));
    let second = files_in(&dir, &["b.txt".to_string()]);
    let (_guard, handle, _terminal, view) = thread_of(cx, three_wait(&second), true);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
    })
    .unwrap();
    attach(cx, handle, &view, &draft);
    write(cx, handle, &view, "the draft");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.queue_edit(1, "two".into(), paths(&second), window, cx))).unwrap();
    assert_eq!((field(cx, &view).as_str(), attached(cx, &view)), ("two", paths(&second)), "the field has the message and its file");
    save_and_restart(cx, handle, &view);
    assert_eq!(field(cx, &view), "two", "a window that opens again has the words of the message in the field");
    assert_eq!(attached(cx, &view), paths(&second), "with its file, and none of the draft's");
    assert_eq!(aside(cx, &view).as_deref(), Some("the draft"), "the draft is aside");
    assert_eq!(aside_files(cx, &view), paths(&draft), "with every file of it");
}

#[gpui_kit::test]
fn a_draft_that_an_older_build_saved_with_more_files_than_a_message_carries_loses_none_of_them(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-apart-older");
    let dir = crate::testkit::scratch::fresh("draft-apart-older-files");
    let files = files_in(&dir, &named("f", MOST_FILES + 1));
    let (_guard, handle, view) = in_the_field(cx, "Codex");
    // The draft as it was written before it carried a mark of what stood in front: the words and the files of both, in one.
    let keys = cx.update(|cx| view.read(cx).draft_keys_all(cx));
    let saved = ChatDraft { text: "the draft\n\nthe reply".into(), files: paths(&files), ..Default::default() };
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &saved).unwrap();
    restart(cx, handle, &view);
    assert_eq!(field(cx, &view), "the draft\n\nthe reply", "the words are in the field as they were saved");
    assert_eq!(attached(cx, &view), paths(&files[..MOST_FILES]), "the field has as many files as a message carries");
    assert_eq!(aside_files(cx, &view), paths(&files[MOST_FILES..]), "and the file that has no room is aside, not let go of");
}
