//! A draft that is the one copy of what a person sent (the messages that waited in the queue of a Thread that is switched, `ChatView::carry_waiting_messages`) is written whole or not at all
//! (`write_chat_draft_whole_in`): never cut to fit, as every other draft is, and never left half done under some of its keys. What a refusal leaves is what was there. Each test has a folder of its own.

use super::*;
use crate::testkit::scratch;
use std::collections::BTreeMap;

fn key(name: &str) -> String {
    format!("chat-pane::{name}")
}

fn words(text: &str) -> ChatDraft {
    ChatDraft { text: text.into(), ..Default::default() }
}

/// Every file under `dir` by its path from there, and what it holds: what a profile holds.
fn held(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, at: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
        let Ok(entries) = fs::read_dir(at) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, found);
            } else if let Ok(bytes) = fs::read(&path) {
                found.insert(path.strip_prefix(root).unwrap().to_path_buf(), bytes);
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(dir, dir, &mut found);
    found
}

/// The folder of the drafts cannot be written, though what it holds can be read (a person's disk that went read-only, a folder that another program took the rights of). False where the rights
/// of a folder do not keep this process out (it runs as the system's own account) and the test has nothing to show.
#[cfg(unix)]
fn read_only(folder: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o500)).unwrap();
    let kept_out = fs::write(folder.join("probe"), b"x").is_err();
    if !kept_out {
        let _ = fs::remove_file(folder.join("probe"));
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
    }
    kept_out
}

#[cfg(unix)]
fn writable(folder: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn a_draft_is_kept_whole_up_to_the_last_byte_that_a_draft_takes_and_not_one_byte_more() {
    assert!(is_kept_whole(&words(&"x".repeat(DRAFT_MAX_BYTES))));
    assert!(!is_kept_whole(&words(&"x".repeat(DRAFT_MAX_BYTES + 1))));
    let a_file = |text: String| ChatDraft { text, files: vec!["/w/notes.md".into()], ..Default::default() };
    assert!(is_kept_whole(&a_file("x".repeat(DRAFT_MAX_BYTES))));
    assert!(!is_kept_whole(&a_file("x".repeat(DRAFT_MAX_BYTES + 1))), "a draft with a file beside its words is cut at the same byte");
    // The mark of what stood in front is a help to a reader, and a draft that loses only that has lost nothing.
    let marked = ChatDraft { text: "own".into(), front: Some(Front { text: "x".repeat(DRAFT_MAX_BYTES + 1), files: Vec::new() }), ..Default::default() };
    assert!(is_kept_whole(&marked));
}

#[test]
fn a_draft_that_is_more_than_a_file_takes_is_refused_and_what_was_kept_stays_as_it_was() {
    let state = scratch::fresh("kept-whole-big");
    let keys = vec![key("session"), key("pane")];
    write_chat_draft_in(&state, &keys, &words("what was written before")).unwrap();
    let queue = vec!["queue-session:/w:s1".to_string()];
    write_queue_in(&state, &queue, &[QueuedLine { text: "run them again".into(), ..Default::default() }]).unwrap();
    let before = held(&state);

    let too_big = ChatDraft { text: format!("run them again\n\n{}", "w".repeat(DRAFT_MAX_BYTES)), ..Default::default() };
    assert!(matches!(write_chat_draft_whole_in(&state, &keys, &too_big), Err(NotKept::TooMuch)));
    assert_eq!(held(&state), before, "no file changed, no cut draft was written, and the saved queue was not touched");
    assert_eq!(read_chat_draft_in(&state, &keys).unwrap().text, "what was written before");
    assert_eq!(read_queue_in(&state, &queue).len(), 1, "the lines are still where the agent left them, and in no draft");
}

#[test]
fn a_refused_draft_goes_through_once_it_is_less_and_is_then_in_every_key_once() {
    let state = scratch::fresh("kept-whole-retry");
    let keys = vec![key("session"), key("pane")];
    write_chat_draft_in(&state, &keys, &words("what was written before")).unwrap();
    let words_of_the_field = "w".repeat(DRAFT_MAX_BYTES - 10);
    let with_the_lines = |own: &str| words(&format!("run them again\n\n{own}"));
    assert!(matches!(write_chat_draft_whole_in(&state, &keys, &with_the_lines(&words_of_the_field)), Err(NotKept::TooMuch)));
    assert_eq!(read_chat_draft_in(&state, &keys).unwrap().text, "what was written before");

    let shorter = with_the_lines("half a thought");
    write_chat_draft_whole_in(&state, &keys, &shorter).unwrap();
    for one in &keys {
        let back = read_chat_draft_in(&state, std::slice::from_ref(one)).expect("every key has the draft");
        assert_eq!(back.text, "run them again\n\nhalf a thought");
        assert_eq!(back.text.matches("run them again").count(), 1, "the lines are there once");
    }
}

#[test]
fn a_folder_that_is_no_folder_refuses_and_leaves_what_is_there() {
    let state = scratch::fresh("kept-whole-no-folder");
    fs::write(state.join("drafts"), b"a file stands where the folder should be").unwrap();
    let before = held(&state);
    let keys = vec![key("session"), key("pane")];
    assert!(matches!(write_chat_draft_whole_in(&state, &keys, &words("run them again")), Err(NotKept::Failed(_))));
    assert_eq!(held(&state), before);
    // The same press, once the folder can be made.
    fs::remove_file(state.join("drafts")).unwrap();
    write_chat_draft_whole_in(&state, &keys, &words("run them again")).unwrap();
    assert_eq!(read_chat_draft_in(&state, &keys).unwrap().text, "run them again");
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_refuses_and_the_draft_that_was_kept_is_read_back_as_it_was() {
    let state = scratch::fresh("kept-whole-read-only");
    let keys = vec![key("session"), key("pane")];
    write_chat_draft_in(&state, &keys, &words("what was written before")).unwrap();
    let before = held(&state);
    let folder = drafts_folder(&state);
    if !read_only(&folder) {
        return;
    }
    let refused = write_chat_draft_whole_in(&state, &keys, &words("run them again\n\nwhat was written before"));
    writable(&folder);
    assert!(matches!(refused, Err(NotKept::Failed(_))), "{refused:?}");
    assert_eq!(held(&state), before, "no piece is left, and no key has the lines");
    assert_eq!(read_chat_draft_in(&state, &keys).unwrap().text, "what was written before");
    write_chat_draft_whole_in(&state, &keys, &words("run them again\n\nwhat was written before")).unwrap();
    assert_eq!(read_chat_draft_in(&state, &keys).unwrap().text, "run them again\n\nwhat was written before");
}

#[cfg(unix)]
#[test]
fn a_key_that_cannot_be_written_after_another_was_puts_the_other_back_as_it_was() {
    // The second key is a link to a file in a folder that cannot be written: it can be read, and the new file cannot be made beside it. The first key is written before that is found out.
    for (kept_before, label) in [(true, "kept-whole-put-back"), (false, "kept-whole-put-away")] {
        let state = scratch::fresh(label);
        let elsewhere = scratch::fresh(&format!("{label}-elsewhere"));
        let first = vec![key("session")];
        if kept_before {
            write_chat_draft_in(&state, &first, &words("kept for the session before")).unwrap();
        }
        fs::create_dir_all(drafts_folder(&state)).unwrap();
        fs::write(elsewhere.join("elsewhere.draft"), b"left alone").unwrap();
        std::os::unix::fs::symlink(elsewhere.join("elsewhere.draft"), draft_path(&state, &key("pane"))).unwrap();
        let before = held(&state);
        if !read_only(&elsewhere) {
            continue;
        }
        let refused = write_chat_draft_whole_in(&state, &[key("session"), key("pane")], &words("run them again"));
        writable(&elsewhere);
        assert!(matches!(refused, Err(NotKept::Failed(_))), "{refused:?}");
        assert_eq!(held(&state), before, "the first key is as it was: its draft back, or the file that was not there not there");
        assert_eq!(fs::read(elsewhere.join("elsewhere.draft")).unwrap(), b"left alone");
    }
}

#[test]
fn a_draft_with_nothing_in_it_writes_nothing_and_takes_nothing_away() {
    let state = scratch::fresh("kept-whole-empty");
    let keys = vec![key("session")];
    write_chat_draft_in(&state, &keys, &words("what was written before")).unwrap();
    let before = held(&state);
    write_chat_draft_whole_in(&state, &keys, &words("  \n")).unwrap();
    assert_eq!(held(&state), before);
}
