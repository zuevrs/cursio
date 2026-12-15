//! A long Thread's rows are written to their file and read back by several threads, each a stretch of the rows, and everything comes out as it does when one pass does it all: the same
//! bytes, the same rows under the same numbers, the same quiet notes for what a damaged file cannot give. The window's own thread asks little of the allocator while it waits.

use super::filed_rows::{lines_of, lines_read, threads_for, written_to, STRETCH, UNREADABLE};
use super::{Detail, How, Item, Rows, Tool, ToolState};
use crate::testkit::alloc::asked_in;
use crate::testkit::scratch::Scratch;
use std::path::Path;

/// `count` rows of the kinds that a file can say, with a checkpoint now and then that only memory holds.
fn long_rows(count: usize) -> Vec<Item> {
    (0..count)
        .map(|at| match at % 6 {
            0 => Item::User { text: format!("Question {at}"), queued: false, files: Vec::new() },
            1 => Item::Thought(format!("Thinking about {at}")),
            2 => Item::Tool(Tool {
                id: format!("call-{at}"),
                title: format!("Ran step {at}"),
                kind: "execute".into(),
                state: ToolState::Done,
                details: vec![Detail::Output(format!("line {at}")), Detail::Exit(0)],
                whole: Vec::new(),
                parent: None,
                agent: None,
                args: Some("{\"path\":\"src\"}".into()),
                purpose: None,
            }),
            3 => Item::Said(format!("# Answer {at}\n\nSome words and `code`.\n")),
            4 => Item::Footer { how: How::Fine, words: format!("done {at}"), secs: at as u64 },
            _ if at % 500 == 5 => Item::Checkpoint { turn: at as u32, scope: "s".into(), root: "/w".into(), files: 2 },
            _ => Item::Note { text: format!("Note {at}"), bad: at % 13 == 0 },
        })
        .collect()
}

fn kept_here(row: &Item) -> bool {
    matches!(row, Item::Checkpoint { .. })
}

/// What a file that takes the rows is given, the pieces one by one: the bytes in the order they came, and the biggest piece.
#[derive(Default)]
struct Pieces {
    bytes: Vec<u8>,
    biggest: usize,
    count: usize,
}

impl std::io::Write for Pieces {
    fn write(&mut self, piece: &[u8]) -> std::io::Result<usize> {
        self.bytes.extend_from_slice(piece);
        self.biggest = self.biggest.max(piece.len());
        self.count += 1;
        Ok(piece.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// What the rows put into a file, and the numbers of the rows that no line can say. MENDED to the new fact that the rows go into the file a wave of stretches at a time (`written_to`) and are
/// no longer made into one text of all of them: the test puts the pieces together and says the same of the bytes as before.
fn written(rows: &[Item]) -> (Vec<u8>, Vec<usize>) {
    let mut file = Pieces::default();
    let kept_at = written_to(&mut file, rows).unwrap();
    (file.bytes, kept_at)
}

fn the_file_of(folder: &Path) -> std::path::PathBuf {
    let mut names: Vec<_> = std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.path()).collect();
    names.sort();
    names.remove(0)
}

#[test]
fn the_rows_of_a_long_thread_are_written_by_several_threads_and_say_what_one_pass_says() {
    for count in [STRETCH * 2, STRETCH * 2 + 1, STRETCH * 3 + 7, STRETCH * 9 + 5, STRETCH * 20] {
        let rows = long_rows(count);
        assert!(threads_for(count) >= 2, "{count} rows are enough for stretches");
        let (text, kept_at) = written(&rows);
        let (one_pass, one_pass_kept) = lines_of(&rows, 0).unwrap();
        assert!(text == one_pass, "{count} rows: the lines are the same bytes in the same order");
        assert_eq!(kept_at, one_pass_kept, "{count} rows: the numbers of the rows that no line can say");
        assert_eq!(kept_at, (0..count).filter(|at| kept_here(&rows[*at])).collect::<Vec<_>>());
    }
}

#[test]
fn the_rows_of_a_long_thread_go_into_their_file_a_stretch_at_a_time_and_never_as_one_piece_of_all_of_them() {
    // A file that was handed the whole text of a Thread in one piece held all of it in memory, twice, while it was written (the stretches, and the text that they were joined into).
    let count = STRETCH * 20;
    let rows = long_rows(count);
    let mut file = Pieces::default();
    written_to(&mut file, &rows).unwrap();
    assert!(file.count >= 20, "a piece for each of the {} stretches at least, and not one for all: {} pieces", count / STRETCH, file.count);
    assert!(file.biggest * 10 < file.bytes.len(), "no piece is a tenth of the file or more: the biggest is {} of {} bytes", file.biggest, file.bytes.len());
    assert!(file.bytes == lines_of(&rows, 0).unwrap().0, "and the pieces say what one pass says, in its order");
}

#[test]
fn the_most_threads_that_work_at_once_are_few_and_a_short_thread_has_none_of_its_own() {
    assert_eq!(threads_for(0), 1);
    assert_eq!(threads_for(STRETCH * 2 - 1), 1, "a Thread of less than two stretches is done where it is asked for");
    assert_eq!(threads_for(STRETCH * 2), 2);
    assert!(threads_for(usize::MAX) <= 8, "however long the Thread is, the threads stay few");
    assert!((1..400).all(|stretches| threads_for(stretches * STRETCH) >= threads_for((stretches - 1) * STRETCH)), "a longer Thread never has fewer threads");
}

#[test]
fn a_file_that_is_read_by_several_threads_says_the_lines_that_one_pass_says() {
    let (whole, _) = lines_of(&long_rows(STRETCH * 2), 0).unwrap();
    let mut damaged: Vec<Vec<u8>> = vec![
        Vec::new(),
        b"\n".to_vec(),
        b"\n\n\n".to_vec(),
        b"no newline and no row".to_vec(),
        b"{\"r\":\"said\",\"text\":\"one\"}".to_vec(),
        b"{\"r\":\"said\",\"text\":\"one\"}\n".to_vec(),
        b"{\"r\":\"said\",\"text\":\"one\"}\n{\"r\":\"said\",\"text\":\"two\"}\n{\"r\":\"said\",\"text\":\"three\"}".to_vec(),
        whole.clone(),
    ];
    for cut in [1, whole.len() / 3, whole.len() / 2 + 7, whole.len() - 1] {
        damaged.push(whole[..cut].to_vec());
    }
    let mut with_garbage = whole.clone();
    with_garbage.splice(whole.len() / 2..whole.len() / 2, b"garbage in the middle\n\n".iter().copied());
    damaged.push(with_garbage);
    let mut long_line = b"{\"r\":\"said\",\"text\":\"".to_vec();
    long_line.extend(std::iter::repeat_n(b'x', 1 << 16));
    long_line.extend_from_slice(b"\"}\n");
    long_line.extend_from_slice(&whole[..whole.len() / 5]);
    damaged.push(long_line);
    for (which, bytes) in damaged.iter().enumerate() {
        let one_pass = lines_read(bytes, 1);
        assert_eq!(one_pass.len(), bytes.iter().filter(|byte| **byte == b'\n').count() + 1, "file {which}: a piece for what is before each newline and one for what follows the last");
        for parts in [2, 3, 5, 8, 13] {
            assert!(lines_read(bytes, parts) == one_pass, "file {which} of {} bytes, cut for {parts} threads: the same lines come out", bytes.len());
        }
    }
}

#[test]
fn a_long_thread_comes_back_from_its_file_as_it_was_whatever_its_length() {
    for count in [STRETCH * 2, STRETCH * 2 + 1, STRETCH * 3 + 7, STRETCH * 9 + 5] {
        let scratch = Scratch::new(&format!("filed-rows-long-{count}"));
        let expected = long_rows(count);
        let mut rows = Rows::new(expected.clone());
        rows.file_away(scratch.path()).unwrap();
        assert!(rows.is_filed(), "{count} rows lie in their file");
        assert_eq!(rows.len(), count, "a count is told without reading them back");
        assert!(*rows == expected, "{count} rows come back as they were, under the same numbers");
        assert!(!rows.is_filed());
        rows.file_away(scratch.path()).unwrap();
        assert!(rows.is_filed(), "and they can be filed once more");
        assert!(*rows == expected, "{count} rows come back again");
    }
}

#[test]
fn a_long_file_that_is_cut_short_gives_the_rows_before_the_cut_and_notes_after_it() {
    let scratch = Scratch::new("filed-rows-long-cut");
    let expected = long_rows(STRETCH * 5 + 3);
    let mut rows = Rows::new(expected.clone());
    rows.file_away(scratch.path()).unwrap();
    let path = the_file_of(scratch.path());
    let bytes = std::fs::read(&path).unwrap();
    // Cut in the middle of a line, so that the line that was cut is no row either (a cut just before a newline leaves a line that is whole).
    let mut at = bytes.len() / 2 + 3;
    while bytes[at] == b'\n' {
        at += 1;
    }
    std::fs::write(&path, &bytes[..at]).unwrap();
    let whole_lines = bytes[..at].iter().filter(|byte| **byte == b'\n').count();
    let note = Item::Note { text: UNREADABLE.into(), bad: true };
    assert_eq!(rows.len(), expected.len(), "every row keeps its number");
    let mut lines_given = 0;
    for (number, was) in expected.iter().enumerate() {
        if kept_here(was) {
            assert!(rows[number] == *was, "row {number} is held by memory and is still there");
        } else if lines_given < whole_lines {
            assert!(rows[number] == *was, "row {number} was in the part of the file that is there");
            lines_given += 1;
        } else {
            assert!(rows[number] == note, "row {number} was in the part that is gone");
        }
    }
    assert!(lines_given > expected.len() / 3 && lines_given < expected.len() * 2 / 3, "about half of the rows were in the part that is there");
}

#[test]
fn a_long_file_that_is_gone_gives_a_quiet_note_for_each_row_it_cannot_give() {
    let scratch = Scratch::new("filed-rows-long-gone");
    let expected = long_rows(STRETCH * 4 + 1);
    let mut rows = Rows::new(expected.clone());
    rows.file_away(scratch.path()).unwrap();
    std::fs::remove_file(the_file_of(scratch.path())).unwrap();
    let note = Item::Note { text: UNREADABLE.into(), bad: true };
    assert_eq!(rows.len(), expected.len());
    for (number, was) in expected.iter().enumerate() {
        if kept_here(was) {
            assert!(rows[number] == *was, "row {number} is held by memory");
        } else {
            assert!(rows[number] == note, "row {number} could not be read back");
        }
    }
}

#[test]
fn the_thread_that_waits_for_a_long_thread_to_be_read_back_asks_for_a_few_blocks_and_not_for_one_a_row() {
    let scratch = Scratch::new("filed-rows-long-asked");
    let count = STRETCH * 8;
    let mut rows = Rows::new(long_rows(count));
    rows.file_away(scratch.path()).unwrap();
    let (read, asked) = asked_in(|| rows.iter().count());
    assert_eq!(read, count);
    assert!(
        asked.requests * 10 < count as u64,
        "the rows were made by the threads that read the lines, so that the one that waits asked for {} blocks for {count} rows",
        asked.requests
    );
}
