//! The rows of a Thread that the person opened are kept for it in a file of its session and opened again when the Thread comes back (`open_rows`): which rows are kept (the calls and the thoughts that
//! were opened and are not at work, the last forty of them), how they are found again in a conversation that is told again with other rows between them, and what the file does (a file for each
//! Thread, the newest thirty, a Thread that is closed for good has none). None of it is about how a row looks.

use super::*;
use crate::chat::{Item, Tool, ToolState};
use crate::testkit::scratch::Scratch;
use open_rows::{MOST_AGE_SECS, MOST_FILES, MOST_ROWS, Left, Rest, forget_in, keys_for, name_of, read_in, rows_to_keep, save_in};

fn call(id: &str, state: ToolState) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: format!("Read {id}"),
        kind: "read".into(),
        state,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn thought(text: &str) -> Item {
    Item::Thought(text.into())
}

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn flipped(keys: &[&str]) -> HashSet<String> {
    keys.iter().map(|key| key.to_string()).collect()
}

#[test]
fn a_call_a_strip_and_a_thought_that_were_opened_are_kept_and_a_row_at_work_never_is() {
    let items = vec![
        user("look at it"),
        call("c1", ToolState::Done),
        thought("The loader is in load.rs"),
        call("c2", ToolState::Done),
        call("c3", ToolState::Running),
        call("", ToolState::Done),
        call("c4", ToolState::Done),
    ];
    // (the case, the rows that the person pressed, the rows at work, the names that are kept)
    type Case<'a> = (&'a str, &'a [&'a str], &'a [usize], Vec<Option<usize>>);
    let cases: [Case<'_>; 6] = [
        ("nothing was opened", &[], &[], vec![]),
        ("a call and a thought", &["tool-1", "thought-2"], &[], vec![Some(1), Some(2)]),
        ("a call that is at work is not kept", &["tool-1", "tool-4"], &[4], vec![Some(1)]),
        ("a thought that is being thought is not kept", &["thought-2", "tool-3"], &[2], vec![Some(3)]),
        ("a call that has no id could not be found again", &["tool-5", "tool-6"], &[], vec![Some(6)]),
        ("what was pressed and is no call or thought is not a row of this", &["code-3-1", "note-0", "err-1", "tool-0", "tool-99"], &[], vec![]),
    ];
    for (name, pressed, at_work, kept) in cases {
        let expected: Vec<String> = kept.iter().flatten().filter_map(|ix| name_of(&items[*ix])).collect();
        assert_eq!(rows_to_keep(&items, &flipped(pressed), |ix| at_work.contains(&ix)), expected, "{name}");
    }
    assert!(name_of(&items[0]).is_none() && name_of(&items[5]).is_none(), "a message and a call with no id have no name");
    assert!(name_of(&thought("   ")).is_none(), "a thought of no words has none");
}

#[test]
fn no_more_than_the_last_forty_rows_of_a_thread_are_kept_and_in_the_order_of_the_thread() {
    let items: Vec<Item> = (0..MOST_ROWS + 20).map(|n| call(&format!("c{n}"), ToolState::Done)).collect();
    let all: HashSet<String> = (0..items.len()).map(|ix| format!("tool-{ix}")).collect();
    let kept = rows_to_keep(&items, &all, |_| false);
    assert_eq!(kept.len(), MOST_ROWS);
    assert_eq!(kept.first().map(String::as_str), Some("call:c20"), "the last forty");
    assert_eq!(kept.last().map(String::as_str), Some("call:c59"));
}

#[test]
fn the_rows_are_found_again_in_a_conversation_that_is_told_again_with_other_rows_between_them() {
    let before = vec![user("look"), call("c1", ToolState::Done), thought("A thought"), call("c2", ToolState::Done), call("c3", ToolState::Done)];
    let kept = rows_to_keep(&before, &flipped(&["tool-1", "thought-2", "tool-4"]), |_| false);
    // The same conversation as the session tells it: the end of a turn and notes stand where they did not, so every place is another.
    let after = vec![
        user("look"),
        Item::Note { text: "Model set.".into(), bad: false },
        call("c1", ToolState::Done),
        thought("A thought"),
        call("c2", ToolState::Done),
        Item::Footer { how: crate::chat::How::Fine, words: "done".into(), secs: 3 },
        call("c3", ToolState::Done),
    ];
    assert_eq!(keys_for(&after, &kept), ["tool-2", "thought-3", "tool-6"]);
    // A row that the session no longer tells is not opened, and what was not kept stays shut.
    let fewer = vec![user("look"), call("c1", ToolState::Done), call("c3", ToolState::Done), thought("Another thought")];
    assert_eq!(keys_for(&fewer, &kept), ["tool-1", "tool-2"]);
    assert!(keys_for(&after, &[]).is_empty());
}

#[test]
fn the_file_of_a_thread_gives_back_what_it_kept_and_nothing_that_is_not_its_own_or_is_old_or_was_kept_for_other_settings() {
    let folder = Scratch::new("open_rows_file");
    let dir = folder.create();
    let rest = Rest::default();
    let rows: Vec<String> = ["call:c1", "thought:00000000000000ab", "call:c9"].iter().map(|row| row.to_string()).collect();
    save_in(dir, "sess-1", &rows, rest, 1_000, MOST_FILES).unwrap();
    assert_eq!(read_in(dir, "sess-1", rest, 1_000).unwrap(), rows, "what was kept");
    assert_eq!(read_in(dir, "sess-2", rest, 1_000), Err(Left::Nothing), "another Thread has none");
    // Another way of setting what is open at rest turns the presses the other way round: the rows are left shut.
    assert_eq!(read_in(dir, "sess-1", Rest { diffs: true, output: false }, 1_000), Err(Left::Nothing));
    // A file that is too old is not read, and one that is its own session's only.
    assert!(matches!(read_in(dir, "sess-1", rest, 1_000 + MOST_AGE_SECS + 1), Err(Left::Why(_))));
    std::fs::copy(dir.join("sess-1.json"), dir.join("sess-3.json")).unwrap();
    assert!(matches!(read_in(dir, "sess-3", rest, 1_000), Err(Left::Why(_))), "a file that says another session is not this Thread's");
    // A file that cannot be read gives none, and is put aside so that the next write does not take what it held.
    std::fs::write(dir.join("sess-4.json"), b"{ not a file").unwrap();
    assert!(matches!(read_in(dir, "sess-4", rest, 1_000), Err(Left::Why(_))));
    assert!(!dir.join("sess-4.json").exists(), "put aside");
}

#[test]
fn a_thread_that_has_no_row_open_has_no_file_and_one_that_is_closed_for_good_loses_its_file() {
    let folder = Scratch::new("open_rows_gone");
    let dir = folder.create();
    let rest = Rest::default();
    let rows = vec!["call:c1".to_string()];
    save_in(dir, "sess-1", &rows, rest, 5, MOST_FILES).unwrap();
    assert!(dir.join("sess-1.json").exists());
    // The last row that was open is shut.
    save_in(dir, "sess-1", &[], rest, 6, MOST_FILES).unwrap();
    assert!(!dir.join("sess-1.json").exists(), "nothing is open: nothing is kept");
    save_in(dir, "sess-2", &rows, rest, 7, MOST_FILES).unwrap();
    forget_in(dir, "sess-2");
    assert_eq!(read_in(dir, "sess-2", rest, 7), Err(Left::Nothing), "its Thread is gone");
    // A name that is not a session's cannot be a name of a file.
    save_in(dir, "../outside", &rows, rest, 8, MOST_FILES).unwrap();
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
}

#[test]
fn the_folder_keeps_the_files_of_the_newest_threads_only() {
    let folder = Scratch::new("open_rows_newest");
    let dir = folder.create();
    let rows = vec!["call:c1".to_string()];
    for n in 0..MOST_FILES + 5 {
        save_in(dir, &format!("sess-{n}"), &rows, Rest::default(), 100 + n as u64, MOST_FILES).unwrap();
    }
    let files = std::fs::read_dir(dir).unwrap().flatten().filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json")).count();
    assert_eq!(files, MOST_FILES);
    // A Thread that already has a file does not make another, and does not take the place of a newer one.
    save_in(dir, "sess-34", &rows, Rest::default(), 500, MOST_FILES).unwrap();
    let files = std::fs::read_dir(dir).unwrap().flatten().filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json")).count();
    assert_eq!(files, MOST_FILES);
}
