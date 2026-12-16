//! What the files a window keeps for a pane and a Thread (the scrollback, the unsent draft, the queue of lines) do when the build that
//! reads them is not the build that wrote them: a step back to an older Cursio meets files of a newer one, and what it cannot read is
//! the person's words and not rubbish, so it is left where it is for the next write, the cap or the age to take, and is never shown
//! as if it were text.

use super::*;

fn folder_of(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-restore-scroll-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

/// The file of a pane as a newer build that writes version `version` of the format would have made it: the same header with the
/// number changed and the header's own checksum made again, so that only the version says that this build cannot read it.
fn of_version(saved: &Saved, version: u32) -> Vec<u8> {
    let mut bytes = encode(saved, FILE_CAP);
    bytes[8..12].copy_from_slice(&version.to_le_bytes());
    let sum = checksum(&bytes[..28]);
    bytes[28..36].copy_from_slice(&sum.to_le_bytes());
    bytes
}

#[test]
fn the_scrollback_of_a_newer_version_is_not_taken_away_by_a_pane_that_asks_for_it() {
    let state = folder_of("scrollback");
    fs::create_dir_all(folder(&state)).unwrap();
    let saved = Saved { cols: 80, rows: 24, saved_at: 1_700_000_000, lines: 2, text: b"one\r\ntwo\r\n".to_vec() };
    let newer = of_version(&saved, VERSION + 1);
    assert!(decode(&newer).is_none(), "the fixture must be a file that this build cannot read");
    fs::write(path(&state, 3), &newer).unwrap();
    assert!(take(&state, 3).is_none());
    assert_eq!(fs::read(path(&state, 3)).unwrap(), newer, "the file of the newer build was taken away or changed");
    // Junk is another thing: it is nobody's, and is gone when it was asked for (`a_pane_that_takes_up_where_another_ended...`).
    fs::write(path(&state, 4), b"CURSCRO").unwrap();
    assert!(take(&state, 4).is_none());
    assert!(!path(&state, 4).exists());
    // And what this build wrote is taken once, as always.
    write(&state, 5, &saved).unwrap();
    assert_eq!(take(&state, 5).map(|taken| taken.text), Some(saved.text.clone()));
    assert!(!path(&state, 5).exists());
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn a_draft_of_a_newer_version_is_neither_shown_as_text_nor_taken_away() {
    let state = folder_of("draft-newer");
    let keys = vec!["chat-session::s-1".to_string(), "chat-cwd::Claude:~/proj".to_string()];
    fs::create_dir_all(drafts_folder(&state)).unwrap();
    let newer = b"\0CURSIO_DRAFT_V2\n{\"text\":\"what I was typing\",\"blocks\":[1,2]}".to_vec();
    fs::write(draft_path(&state, &keys[0]), &newer).unwrap();
    assert_eq!(read_chat_draft_in(&state, &keys), None, "the header and the JSON of the newer build were shown as a draft");
    assert_eq!(read_draft_in(&state, &keys), None);
    assert_eq!(fs::read(draft_path(&state, &keys[0])).unwrap(), newer, "the draft of the newer build was taken away");
    // The next key is still looked at: a draft of this build under the other name comes back.
    write_draft_in(&state, &keys[1..], "typed in the folder").unwrap();
    assert_eq!(read_draft_in(&state, &keys).as_deref(), Some("typed in the folder"));
    // And the next draft written for the key takes the place of the one that could not be read.
    write_draft_in(&state, &keys[..1], "typed after the step back").unwrap();
    assert_eq!(read_draft_in(&state, &keys).as_deref(), Some("typed after the step back"));
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn a_draft_or_a_queue_that_cannot_be_read_stays_until_the_next_one_is_written_over_it() {
    let state = folder_of("unreadable");
    let keys = vec!["chat-session::s-2".to_string()];
    fs::create_dir_all(drafts_folder(&state)).unwrap();
    fs::create_dir_all(queues_folder(&state)).unwrap();
    // A structured draft whose field has another type now, and a draft that is not text.
    let retyped = b"\0CURSIO_DRAFT_V1\n{\"text\":5}".to_vec();
    fs::write(draft_path(&state, &keys[0]), &retyped).unwrap();
    assert_eq!(read_chat_draft_in(&state, &keys), None);
    assert_eq!(fs::read(draft_path(&state, &keys[0])).unwrap(), retyped, "the draft was taken away");
    let not_text = vec![0xff, 0xfe, 0x00, 0x41];
    fs::write(draft_path(&state, &keys[0]), &not_text).unwrap();
    assert_eq!(read_chat_draft_in(&state, &keys), None);
    assert_eq!(fs::read(draft_path(&state, &keys[0])).unwrap(), not_text, "the file that is not text was taken away");
    // A queue of lines in a shape that a newer build writes.
    let newer = br#"[{"text":"first","files":[7]}]"#.to_vec();
    fs::write(queue_path(&state, &keys[0]), &newer).unwrap();
    assert!(read_queue_in(&state, &keys).is_empty());
    assert_eq!(fs::read(queue_path(&state, &keys[0])).unwrap(), newer, "the queue was taken away");
    let items = vec![QueuedLine { text: "this build's line".into(), files: Vec::new(), ..QueuedLine::default() }];
    write_queue_in(&state, &keys, &items).unwrap();
    assert_eq!(read_queue_in(&state, &keys), items);
    let _ = fs::remove_dir_all(&state);
}
