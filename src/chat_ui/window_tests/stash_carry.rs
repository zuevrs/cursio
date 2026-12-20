//! The draft that Control-S put aside in a Thread (`draft_stash`) goes on with the Thread that takes the place of the one that is put back in its pane (a restart, a switch of agent, a new session that
//! goes on from a summary: `carry_over` and `restore_after_restart`). It is a copy read from the Thread that stays where it is until it is let go of, so a start that does not come loses nothing; it is
//! put in the new Thread's slot as it was, once, and the messages that waited come after it. No agent runs: what the window says to it is read with `said_so`.

use super::stash_overflow::{attached_file, files_named, said, send, slot};
use super::*;
use crate::chat_ui::draft_stash::Stash;

/// The Thread that takes the place is a new one: what the old one held is not in it, and it is given the copy. `forget_saved` is the pane's own step, which lets go of what the old Thread saved
/// (`Workspace::replace_chat_in_pane`) before it gives the copy.
fn put_in_a_new_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, forget_saved: bool) {
    let carry = cx.update(|cx| view.read(cx).carry_over(cx));
    if forget_saved {
        cx.update(|cx| view.read(cx).draft_forget(cx));
    }
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.stash = None;
            view.files.clear();
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.empty = true;
            view.restore_after_restart(carry, None, window, cx);
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_draft_that_was_put_aside_goes_on_with_the_thread_that_takes_its_place_and_is_the_old_ones_until_then(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("stash-carry-aside");
    let (aside, own) = (files_named(&dir, "a", 2), files_named(&dir, "b", 1));
    // A draft with two files is put aside with Control-S, and another is written after it.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("put aside", window, cx));
            view.attach(&aside.iter().map(PathBuf::from).collect::<Vec<_>>(), cx);
            assert!(view.stash_key(window, cx), "the draft is put aside");
            view.composer.update(cx, |input, cx| input.set_value("in the field", window, cx));
            view.attach(&[PathBuf::from(&own[0])], cx);
        })
    })
    .unwrap();
    let _copy = cx.update(|cx| view.read(cx).carry_over(cx));
    assert_eq!(slot(cx, &view), Some(("put aside".to_string(), aside.clone())), "the Thread that stays where it is keeps its slot: what is carried is a copy");
    put_in_a_new_thread(cx, handle, &view, false);
    assert_eq!(cx.update(|cx| (view.read(cx).draft(cx), view.read(cx).attached())), ("in the field".to_string(), own.clone()), "the field comes with it");
    assert_eq!(slot(cx, &view), Some(("put aside".to_string(), aside.clone())), "and so does what was put aside, whole");
    // The message that is sent from the field carries its own files and none of the draft's, and the draft comes back after it.
    forget_told();
    send(cx, handle, &view);
    assert_eq!(said(), [("in the field".to_string(), own.clone())]);
    assert_eq!(cx.update(|cx| (view.read(cx).draft(cx), view.read(cx).attached())), ("put aside".to_string(), aside), "the draft that was put aside is in the field once that message is sent");
    assert_eq!(slot(cx, &view), None);
}

#[gpui_kit::test]
fn the_files_that_a_restart_put_aside_go_on_with_the_next_restart_and_all_seventeen_reach_messages_once(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("stash-carry-seventeen");
    let all = files_named(&dir, "f", 17);
    let waiting = vec![("one".to_string(), all[..8].to_vec()), ("two".to_string(), all[8..16].to_vec()), ("three".to_string(), all[16..].to_vec())];
    // The Thread is started again, and the messages that waited come back: eight files in the field, nine aside.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_back_waiting(&waiting, window, cx))).unwrap();
    assert_eq!(slot(cx, &view), Some((String::new(), all[8..].to_vec())));
    // It is started again before anything is sent: what is aside goes on, and the field with it.
    put_in_a_new_thread(cx, handle, &view, false);
    assert_eq!(cx.update(|cx| view.read(cx).attached()), all[..8].to_vec());
    assert_eq!(slot(cx, &view), Some((String::new(), all[8..].to_vec())), "the nine are still aside, in order");
    forget_told();
    for _ in 0..3 {
        send(cx, handle, &view);
    }
    assert_eq!(said().into_iter().map(|(_, files)| files).collect::<Vec<_>>(), [all[..8].to_vec(), all[8..16].to_vec(), all[16..].to_vec()], "every file went, once, in the order that the messages were sent");
    assert_eq!(slot(cx, &view), None);
}

#[gpui_kit::test]
fn a_thread_that_is_given_its_own_copy_back_has_the_draft_aside_once_and_one_that_is_given_nothing_keeps_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("stash-carry-own");
    let file = files_named(&dir, "c", 1);
    view.update(cx, |view, _| view.stash = Some(Stash { text: "mine".into(), files: file.iter().map(|path| attached_file(path)).collect(), ..Default::default() }));
    // The pane puts the Thread back with what it held (a switch that goes to the same view): the slot is set from the copy, and the words are not there twice.
    cx.update_window(handle, |_, window, cx| {
        let carry = view.read(cx).carry_over(cx);
        view.update(cx, |view, cx| view.restore_after_restart(carry, None, window, cx));
    })
    .unwrap();
    assert_eq!(slot(cx, &view), Some(("mine".to_string(), file.clone())));
    // A Thread that is given no draft (the Thread of a fork is: `Default`) keeps the one it has aside.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.restore_after_restart(Default::default(), Some("a brief".into()), window, cx))).unwrap();
    assert_eq!(slot(cx, &view), Some(("mine".to_string(), file)));
}

#[gpui_kit::test]
fn the_draft_that_goes_on_with_the_new_thread_is_on_the_disk_at_once_though_its_field_is_empty(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("stash-carry-saved");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("stash-carry-saved-files");
    let aside = files_named(&dir, "s", 2);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("put aside", window, cx));
            view.attach(&aside.iter().map(PathBuf::from).collect::<Vec<_>>(), cx);
            assert!(view.stash_key(window, cx), "the draft is put aside, and the field is empty");
        })
    })
    .unwrap();
    // The pane lets go of what the Thread before it saved, and an empty field makes no change that would save the slot of the one that takes its place.
    let state = crate::scrollsave::draft_state_dir().expect("the test has a folder of its own");
    put_in_a_new_thread(cx, handle, &view, true);
    let saved = cx.update(|cx| crate::scrollsave::read_chat_draft_in(&state, &view.read(cx).draft_keys_all(cx)));
    let saved = saved.expect("the draft that was put aside is saved");
    assert_eq!((saved.text.as_str(), saved.files), ("put aside", aside), "with its words and its files");
}
