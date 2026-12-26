//! The slot of the draft (`draft_stash`) can hold more files than a message carries: the files of the messages that waited in a Thread that was started again come into it past the most
//! (`take_back_waiting`). When the slot comes back into the field, the field takes as many as a message carries and the rest STAYS in the slot, in order, with no words of its own, to come
//! with the next message that is sent: each file reaches a message once, none is let go of for want of room, and the Thread says as attaching does that some were not attached. No agent runs:
//! what the window says to it is read with `said_so`.

use super::*;
use crate::chat::Input;
use crate::chat_ui::draft_stash::Stash;

/// The files `names` made in `dir`, as the paths that a message names them by.
pub(super) fn made(dir: &Path, names: &[String]) -> Vec<String> {
    names
        .iter()
        .map(|name| {
            let path = dir.join(name);
            std::fs::write(&path, name).unwrap();
            path.to_string_lossy().into_owned()
        })
        .collect()
}

pub(super) fn files_named(dir: &Path, prefix: &str, count: usize) -> Vec<String> {
    made(dir, &(1..=count).map(|n| format!("{prefix}{n:02}.txt")).collect::<Vec<_>>())
}

pub(super) fn attached_file(path: &str) -> Attached {
    Attached { path: path.to_string(), size: 1, lines: Some(1), pill: None }
}

/// What the slot holds: its words and the paths of its files, in order; none where nothing is put aside.
pub(super) fn slot(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<(String, Vec<String>)> {
    cx.update(|cx| view.read(cx).stash.as_ref().map(|stash| (stash.text.clone(), stash.files.iter().map(|file| file.path.clone()).collect())))
}

/// The notes of the Thread that say a file was not attached, in order.
pub(super) fn not_attached(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        log.items
            .iter()
            .filter_map(|item| match item {
                Item::Note { text, .. } if text.contains("not attached") => Some(text.clone()),
                _ => None,
            })
            .collect()
    })
}

/// A press on Send, and the messages that the Thread said to the agent since `forget_told`, each as its words and the files that went along.
pub(super) fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
}

pub(super) fn said() -> Vec<(String, Vec<String>)> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::Say { text, files } => Some((text, files)),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn the_files_of_three_messages_that_waited_with_eight_eight_and_one_reach_three_messages_each_once_and_in_order(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("stash-overflow-seventeen");
    let all = files_named(&dir, "f", 17);
    // Three messages waited with eight, eight and one file: the field takes the first eight and the other nine are put aside.
    let waiting = vec![("one".to_string(), all[..8].to_vec()), ("two".to_string(), all[8..16].to_vec()), ("three".to_string(), all[16..].to_vec())];
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_back_waiting(&waiting, window, cx))).unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).attached()), all[..8].to_vec());
    assert_eq!(slot(cx, &view), Some((String::new(), all[8..].to_vec())), "nine are aside, in order");
    forget_told();
    // The first message goes with the words of all three and the first eight files. The slot comes into the field: it takes eight of the nine and the seventeenth stays aside.
    send(cx, handle, &view);
    assert_eq!(cx.update(|cx| view.read(cx).attached()), all[8..16].to_vec(), "the next eight are in the field");
    assert_eq!(slot(cx, &view), Some((String::new(), all[16..].to_vec())), "and the one that had no room is aside still: it was not let go of for want of room");
    send(cx, handle, &view);
    assert_eq!(cx.update(|cx| view.read(cx).attached()), all[16..].to_vec(), "the last file comes into the field once the second message is sent");
    assert_eq!(slot(cx, &view), None, "nothing is aside then");
    send(cx, handle, &view);
    assert_eq!(slot(cx, &view), None);
    assert_eq!(cx.update(|cx| view.read(cx).attached()), Vec::<String>::new(), "and no file is brought a second time");
    let said = said();
    assert_eq!(
        said.iter().map(|(_, files)| files.clone()).collect::<Vec<_>>(),
        [all[..8].to_vec(), all[8..16].to_vec(), all[16..].to_vec()],
        "three messages went, with eight, eight and one file: every file once, in the order that the messages were sent"
    );
    assert_eq!(said[0].0, "one\n\ntwo\n\nthree", "the words of the three went with the first");
    assert_eq!((said[1].0.as_str(), said[2].0.as_str()), ("", ""), "the others have the files alone");
    assert_eq!(not_attached(&terminal, cx), ["9 files were not attached: a message can carry up to 8 files", "1 file was not attached: a message can carry up to 8 files"], "the Thread said so each time a file waited");
}

#[gpui_kit::test]
fn a_draft_put_aside_with_more_files_than_a_message_carries_brings_its_words_with_the_first_files_and_the_rest_with_the_next_message(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("stash-overflow-words");
    let all = files_named(&dir, "d", 12);
    view.update(cx, |view, _| view.stash = Some(Stash { text: "the draft".into(), files: all.iter().map(|path| attached_file(path)).collect(), ..Default::default() }));
    forget_told();
    // A message is sent from an empty field and the slot comes back after it; the words of the draft are in the field with eight files, and four stay aside without the words.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.stash_key(window, cx))).unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "the draft");
    assert_eq!(cx.update(|cx| view.read(cx).attached()), all[..8].to_vec());
    assert_eq!(slot(cx, &view), Some((String::new(), all[8..].to_vec())), "four are aside, and their words are in the field");
    assert_eq!(not_attached(&terminal, cx), ["4 files were not attached: a message can carry up to 8 files"]);
    send(cx, handle, &view);
    send(cx, handle, &view);
    assert_eq!(said(), [("the draft".to_string(), all[..8].to_vec()), (String::new(), all[8..].to_vec())], "the words went once, with the first eight; the four went with the next message and nothing was said twice");
    assert_eq!(slot(cx, &view), None);
}

#[gpui_kit::test]
fn the_key_pressed_again_puts_the_files_aside_and_brings_them_back_without_losing_or_doubling_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("stash-overflow-again");
    let all = files_named(&dir, "k", 12);
    view.update(cx, |view, _| view.stash = Some(Stash { files: all.iter().map(|path| attached_file(path)).collect(), ..Default::default() }));
    let press = |cx: &mut TestAppContext| assert!(cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.stash_key(window, cx))).unwrap(), "the key was taken");
    // On the empty field the key brings the slot back: eight come and four stay aside.
    press(cx);
    assert_eq!(cx.update(|cx| view.read(cx).attached()), all[..8].to_vec());
    assert_eq!(slot(cx, &view), Some((String::new(), all[8..].to_vec())));
    // The key again, with files in the field, puts them aside after the four that are there: twelve, each once.
    press(cx);
    assert_eq!(cx.update(|cx| view.read(cx).attached()), Vec::<String>::new());
    assert_eq!(slot(cx, &view), Some((String::new(), [all[8..].to_vec(), all[..8].to_vec()].concat())), "the files that waited stand first, then the ones that were in the field");
    // And once more on the empty field: the first eight come, the other four stay, and the twelve are still twelve.
    press(cx);
    let (field, aside) = (cx.update(|cx| view.read(cx).attached()), slot(cx, &view).map(|(_, files)| files).unwrap_or_default());
    assert_eq!((field.len(), aside.len()), (8, 4));
    let mut every: Vec<String> = field.iter().chain(&aside).cloned().collect();
    every.sort();
    assert_eq!(every, all, "every file is in the field or in the slot, once");
}

#[gpui_kit::test]
fn an_unavailable_file_blocks_retry_without_taking_a_place_from_overflow(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("stash-overflow-gone");
    let all = files_named(&dir, "g", 10);
    view.update(cx, |view, _| view.stash = Some(Stash { text: "words".into(), files: all.iter().map(|path| attached_file(path)).collect(), ..Default::default() }));
    std::fs::remove_file(&all[1]).unwrap();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.stash_key(window, cx))).unwrap();
    let there: Vec<String> = all.iter().enumerate().filter(|(at, _)| *at != 1).map(|(_, path)| path.clone()).collect();
    // The vanished path now blocks a partial send until restored or removed.
    assert_eq!(cx.update(|cx| view.read(cx).attached()), all[..9].to_vec());
    assert_eq!(slot(cx, &view), Some((String::new(), there[8..].to_vec())), "the ninth that is there is aside, and the one that is gone is not");
    assert!(view.update(cx, |view, cx| view.refuses_missing(cx)));
    std::fs::write(&all[1], "back").unwrap();
    assert!(view.update(cx, |view, cx| view.refuses_missing(cx)), "the field is full");
    assert!(view.update(cx, |view, _| view.is_missing(&all[1])));
    view.update(cx, |view, _| { view.files.pop(); });
    assert!(!view.update(cx, |view, cx| view.refuses_missing(cx)));
    assert_eq!(view.update(cx, |view, _| view.attached()), all[..8]);
}
