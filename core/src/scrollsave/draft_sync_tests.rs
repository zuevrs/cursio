//! The draft of a field is written on the window's own thread, at every pause in the typing. It takes its place whole, and the typing does not wait
//! for the disk: a flush is 4 to 40 ms on a quiet disk and much more on a busy one, once for each key that the pane has a draft under.

use super::*;
use crate::atomic_file::kit;

#[test]
fn a_draft_is_written_whole_and_the_typing_does_not_wait_for_the_disk() {
    let state = kit::folder("draft-sync");
    let keys = vec!["chat-session::s-1".to_string(), "chat-cwd::Claude:~/proj".to_string()];
    let before = kit::synced_here();
    write_draft_in(&state, &keys, "half-typed prompt").unwrap();
    assert_eq!(kit::synced_here() - before, 0, "words are no wait for the disk, under either key");
    assert_eq!(read_draft_in(&state, &keys[1..]).as_deref(), Some("half-typed prompt"), "and they are there under the second key");
    let with_a_file = ChatDraft { text: "words and a file".into(), files: vec!["/tmp/a.rs".into()], ..Default::default() };
    write_chat_draft_in(&state, &keys, &with_a_file).unwrap();
    assert_eq!(kit::synced_here() - before, 0, "words with a file are none either");
    assert_eq!(read_chat_draft_in(&state, &keys[1..]), Some(with_a_file), "and they are read back whole");
    let _ = fs::remove_dir_all(&state);
}
