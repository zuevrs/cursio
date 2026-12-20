//! The messages that waited, carried into the draft of the pane that a form switch lets go of (`ChatView::carry_waiting_messages`), are written whole or not at all. The draft is the one copy of them that
//! outlives the Thread, so a draft that the messages and the words together would make more than a file takes, or a folder that cannot be written, is a refusal that leaves every file as it was (the
//! saved queue of the agent included): nothing is cut to fit, nothing is half done, and the same press goes through once the cause is gone, with each message in the draft once. The drafts are the test's own, in a
//! folder of their own, and no window is made.

use crate::chat_ui::ChatView;
use crate::scrollsave::{ChatDraft, DRAFT_MAX_BYTES, NotKept, QueuedLine, read_chat_draft_in, read_queue_in, write_chat_draft_in, write_queue_in};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SESSION: &str = "chat-session::whole";
const QUEUE: &str = "queue-session:/w:whole";

fn pane(number: u32) -> String {
    format!("chat-pane::{number}")
}

fn words(text: &str, files: &[&str]) -> ChatDraft {
    ChatDraft { text: text.into(), files: files.iter().map(|file| file.to_string()).collect(), ..Default::default() }
}

fn waited(messages: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    messages.iter().map(|(text, files)| (text.to_string(), files.iter().map(|file| file.to_string()).collect())).collect()
}

/// Every file under `dir` by its path from there, and what it holds.
fn held(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, at: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
        let Ok(entries) = std::fs::read_dir(at) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, found);
            } else if let Ok(bytes) = std::fs::read(&path) {
                found.insert(path.strip_prefix(root).unwrap().to_path_buf(), bytes);
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(dir, dir, &mut found);
    found
}

/// The Thread's draft kept under the session and the number of its pane, and the line that its agent holds in the saved queue of the session.
fn thread_with_a_line_waiting(dir: &Path, own: &ChatDraft) {
    write_chat_draft_in(dir, &[SESSION.to_string(), pane(61)], own).unwrap();
    write_queue_in(dir, &[QUEUE.to_string()], &[QueuedLine { text: "run them again".into(), ..Default::default() }]).unwrap();
}

#[test]
fn messages_and_words_that_are_more_than_a_draft_holds_are_refused_with_every_file_as_it_was_and_go_through_once_the_words_are_less() {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("whole-too-much");
    let dir: &Path = drafts.path();
    // The words of the field fill the draft but for a few bytes: the messages that come in front of them are the few bytes more.
    let own = format!("{}THE END OF WHAT WAS WRITTEN", "w".repeat(DRAFT_MAX_BYTES - 40));
    thread_with_a_line_waiting(dir, &words(&own, &["/w/own.png"]));
    let before = held(dir);

    let waiting = waited(&[("run them again", &[]), ("and read the notes", &["/w/notes.md"])]);
    let refused = ChatView::carry_waiting_messages("", 61, Some("whole"), &waiting);
    assert!(matches!(refused, Err(NotKept::TooMuch)), "{refused:?}");
    assert_eq!(held(dir), before, "not a byte of any draft or of the saved queue changed, and no cut draft was written");
    let back = read_chat_draft_in(dir, &[pane(61)]).unwrap();
    assert!(back.text.ends_with("THE END OF WHAT WAS WRITTEN"), "the end of the words is where it was");
    assert_eq!(read_queue_in(dir, &[QUEUE.to_string()]).len(), 1, "the line is still in the saved queue, and in no draft");
    assert!(!back.text.contains("run them again"));

    // The person writes less, and the same press carries the messages in front of what is left, once.
    write_chat_draft_in(dir, &[SESSION.to_string(), pane(61)], &words("half a thought", &["/w/own.png"])).unwrap();
    assert!(ChatView::carry_waiting_messages("", 61, Some("whole"), &waiting).unwrap());
    for key in [pane(61), SESSION.to_string()] {
        let back = read_chat_draft_in(dir, &[key]).expect("every key has the draft");
        assert_eq!(back.text, "run them again\n\nand read the notes\n\nhalf a thought");
        assert_eq!(back.files, ["/w/notes.md", "/w/own.png"], "each file once, the files of the messages first");
        assert_eq!(back.text.matches("run them again").count(), 1);
    }
}

#[test]
fn messages_that_fill_a_draft_to_its_last_byte_are_carried_whole() {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("whole-edge");
    let dir: &Path = drafts.path();
    thread_with_a_line_waiting(dir, &ChatDraft::default());
    assert!(ChatView::carry_waiting_messages("", 61, Some("whole"), &waited(&[(&"x".repeat(DRAFT_MAX_BYTES), &[])])).unwrap());
    assert_eq!(read_chat_draft_in(dir, &[pane(61)]).unwrap().text.len(), DRAFT_MAX_BYTES, "the whole of it, to the byte");
}

#[test]
fn messages_that_are_one_byte_more_than_a_draft_holds_are_refused() {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("whole-edge-over");
    let dir: &Path = drafts.path();
    thread_with_a_line_waiting(dir, &ChatDraft::default());
    let before = held(dir);
    let refused = ChatView::carry_waiting_messages("", 61, Some("whole"), &waited(&[(&"x".repeat(DRAFT_MAX_BYTES + 1), &[])]));
    assert!(matches!(refused, Err(NotKept::TooMuch)), "{refused:?}");
    assert_eq!(held(dir), before);
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_is_a_refusal_that_leaves_the_draft_as_it_was_and_the_same_press_goes_through_once_it_can() {
    use std::os::unix::fs::PermissionsExt;
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("whole-read-only");
    let dir: &Path = drafts.path();
    thread_with_a_line_waiting(dir, &words("half a thought", &[]));
    let before = held(dir);
    let folder = crate::scrollsave::drafts_folder(dir);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o500)).unwrap();
    if std::fs::write(folder.join("probe"), b"x").is_ok() {
        // This process is not kept out of a folder by its rights (it is the system's own account): there is nothing to show.
        let _ = std::fs::remove_file(folder.join("probe"));
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
        return;
    }
    let waiting = waited(&[("run them again", &[]), ("and read the notes", &["/w/notes.md"])]);
    let refused = ChatView::carry_waiting_messages("", 61, Some("whole"), &waiting);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(matches!(refused, Err(NotKept::Failed(_))), "{refused:?}");
    assert_eq!(held(dir), before, "the draft that was kept, and the saved queue, are as they were; no piece is left");
    assert_eq!(read_chat_draft_in(dir, &[pane(61)]).unwrap().text, "half a thought");

    assert!(ChatView::carry_waiting_messages("", 61, Some("whole"), &waiting).unwrap());
    let back = read_chat_draft_in(dir, &[pane(61)]).unwrap();
    assert_eq!(back.text, "run them again\n\nand read the notes\n\nhalf a thought");
    assert_eq!(back.text.matches("run them again").count(), 1, "the refusal left none behind, so the lines are there once");
}
