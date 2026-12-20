//! The files of the messages that waited in the queue of a Thread that is started again (`take_back_waiting`) can be more than a message carries (`MOST_FILES`). The field takes as many as a message
//! carries, each once and in the order the messages were sent, and the rest are put aside in the slot of the draft (`draft_stash`), in the same order and after what is there: none is let go of, the most
//! that a message carries is as it was, and nothing is sent. The Thread says in the words that attaching has that some files were not attached.

use super::*;

/// The files `names` made in `dir`, as the paths that a message names them by.
fn made(dir: &Path, names: &[String]) -> Vec<String> {
    names
        .iter()
        .map(|name| {
            let path = dir.join(name);
            std::fs::write(&path, name).unwrap();
            path.to_string_lossy().into_owned()
        })
        .collect()
}

/// What the slot of the draft holds: its words and the paths of its files, in order; none where nothing is put aside.
fn slot(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<(String, Vec<String>)> {
    cx.update(|cx| view.read(cx).stash.as_ref().map(|stash| (stash.text.clone(), stash.files.iter().map(|file| file.path.clone()).collect())))
}

/// The notes of the Thread that say a file was not attached, in order.
fn not_attached(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Vec<String> {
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

#[gpui_kit::test]
fn the_files_of_waiting_messages_past_what_a_message_carries_are_put_aside_in_order_and_none_is_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("restart-files-over");
    let names: Vec<String> = (1..=12).map(|n| format!("f{n:02}.txt")).collect();
    let all = made(&dir, &names);
    // Three messages waited, with five, four and three files: twelve, which are four more than a message carries.
    let waiting = vec![("first".to_string(), all[..5].to_vec()), ("second".to_string(), all[5..9].to_vec()), ("third".to_string(), all[9..].to_vec())];
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_back_waiting(&waiting, window, cx))).unwrap();
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.draft(cx), "first\n\nsecond\n\nthird", "every message comes back in the words");
        assert_eq!(view.attached(), all[..8].to_vec(), "the field takes as many files as a message carries, in the order the messages were sent");
    });
    assert_eq!(slot(cx, &view), Some((String::new(), all[8..].to_vec())), "the four that have no room are aside in the order they were sent, with no words of their own");
    assert_eq!(not_attached(&terminal, cx), ["4 files were not attached: a message can carry up to 8 files"], "and the Thread says so once");
}

#[gpui_kit::test]
fn a_file_that_the_field_has_already_takes_no_room_and_the_room_that_is_left_is_all_that_the_field_takes(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("restart-files-room");
    let names: Vec<String> = ["own-1.txt", "own-2.txt", "own-3.txt", "w1.txt", "w2.txt", "w3.txt", "w4.txt", "w5.txt", "w6.txt"].iter().map(|name| name.to_string()).collect();
    let all = made(&dir, &names);
    let (own, more) = all.split_at(3);
    // The field holds three files, and the first message that comes back names one of them again.
    let held: Vec<PathBuf> = own.iter().map(PathBuf::from).collect();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(&held, cx))).unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).attached()), own.to_vec());
    let waiting = vec![("one".to_string(), vec![own[1].clone(), more[0].clone(), more[1].clone()]), ("two".to_string(), more[2..].to_vec())];
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_back_waiting(&waiting, window, cx))).unwrap();
    // Six files are new, the field has room for five of them, and the one that it has is not attached twice.
    assert_eq!(cx.update(|cx| view.read(cx).attached()), [own.to_vec(), more[..5].to_vec()].concat(), "the files of the field first, then the room that is left is filled in the order the messages were sent");
    assert_eq!(slot(cx, &view), Some((String::new(), more[5..].to_vec())), "the sixth is aside");
    assert_eq!(not_attached(&terminal, cx), ["1 file was not attached: a message can carry up to 8 files"]);
}

#[gpui_kit::test]
fn files_that_are_put_aside_stand_after_a_draft_that_was_aside_already_and_its_words_stay_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("restart-files-after-draft");
    let names: Vec<String> = std::iter::once("older.txt".to_string()).chain((1..=9).map(|n| format!("w{n}.txt"))).collect();
    let all = made(&dir, &names);
    // A draft with a file of its own was put aside with Control-S.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("a draft", window, cx));
            view.attach(&[PathBuf::from(&all[0])], cx);
            assert!(view.stash_key(window, cx), "the draft is put aside");
        })
    })
    .unwrap();
    assert_eq!(slot(cx, &view), Some(("a draft".to_string(), all[..1].to_vec())));
    // Nine files wait, in two messages: the field is empty and takes eight.
    let waiting = vec![("one".to_string(), all[1..5].to_vec()), ("two".to_string(), all[5..].to_vec())];
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_back_waiting(&waiting, window, cx))).unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).attached()), all[1..9].to_vec(), "the field takes eight, in the order the messages were sent");
    assert_eq!(slot(cx, &view), Some(("a draft".to_string(), [all[..1].to_vec(), all[9..].to_vec()].concat())), "the ninth stands after the file of the draft, and the words of the draft are as they were");
}
