//! A file that does not go along with the message is told, and not skipped (b4846): a path that cannot be read (the file is gone, or it never was) leaves a line in the Thread that says
//! which and why, as a file that is too large or a picture for an agent that takes none always did, and a file that the message has no room for is counted in one line (b4924,
//! `attach_limits`; the merge of the two packs keeps that line and not one line for each file). A folder is no file and a file that is attached already is attached once: those two
//! stay as they were, for neither loses anything.

use super::*;

/// What the Thread has said as quiet or red notes, in order.
fn notes(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| {
        terminal
            .read(cx)
            .chat()
            .map(|log| {
                log.items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Note { text, .. } => Some(text.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

fn file(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, "text\n").unwrap();
    path
}

#[gpui_kit::test]
fn a_file_that_is_gone_is_told_by_its_name_and_the_reason(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("attach-says-why");
    let there = file(&dir, "there.txt");
    let gone = dir.join("gone.txt");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(&[gone.clone(), there.clone()], cx))).unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).attached()), [there.to_string_lossy().to_string()], "the file that is there goes along, and the one that is gone does not");
    let told = notes(cx, &terminal);
    assert!(
        told.iter().any(|note| note.contains("gone.txt") && note.contains("was not attached") && note.contains("it is not there")),
        "the file that is gone is named, with why: {told:?}"
    );
    assert!(told.iter().all(|note| !note.contains("there.txt")), "and nothing is said of the one that went: {told:?}");
    assert!(told.iter().all(|note| !note.contains("os error")), "the reason is the Thread's words, not the system's: {told:?}");
}

#[gpui_kit::test]
fn a_file_that_the_message_has_no_room_for_is_counted_and_one_that_is_there_already_or_a_folder_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("attach-no-room");
    let files: Vec<PathBuf> = (0..9).map(|at| file(&dir, &format!("f{at}.txt"))).collect();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(&files[..8], cx))).unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).attached().len()), 8, "eight go along");
    assert!(notes(cx, &terminal).is_empty(), "and nothing is said of them: {:?}", notes(cx, &terminal));
    // The same file again is one file, and a folder is for the words of the message (`path_words`): neither loses anything, so neither is told.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(&[files[0].clone(), dir.clone()], cx))).unwrap();
    assert!(notes(cx, &terminal).is_empty(), "{:?}", notes(cx, &terminal));
    // The ninth has no room: it is counted in the one line of the merged packs (the line of b4924 stands), and the files that went stay the eight.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(&files[8..], cx))).unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).attached().len()), 8);
    let told = notes(cx, &terminal);
    assert_eq!(told, ["1 file was not attached: 8 files are the most that go along with a message"], "the file with no room is counted: {told:?}");
}
