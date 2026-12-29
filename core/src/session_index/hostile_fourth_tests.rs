//! The fourth pass of the audit `night_hostile_sessions`: two cells of the index of the words said in the Threads that no one had. A session file of 100,000 tiny lines (a message
//! of one letter, an empty line, a line that is not JSON), read and made into an index with the good line at its end still found; and an index file of 100,000 tiny Threads, read
//! back whole or not at all. (One session that two files tell of is in `same_session_twice_tests`.)

use super::*;
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;
use serde_json::json;
use std::time::Duration;

fn line(text: &str) -> String {
    json!({"type": "user", "message": {"content": text}}).to_string()
}

fn ids_found(index: &Index, query: &str) -> Vec<String> {
    index.search(&Words::parse(query).expect("a word"), 50).hits.into_iter().map(|hit| hit.id).collect()
}

/// What a session file of tiny lines is made of, and how many Threads and messages it says in the index (the line that says `zebra` is the last of the file).
fn tiny(name: &str, make: impl Fn(usize) -> String, count: usize) -> (String, Vec<u8>) {
    let mut bytes = Vec::with_capacity(count * 48);
    for n in 0..count {
        bytes.extend_from_slice(make(n).as_bytes());
        bytes.push(b'\n');
    }
    bytes.extend_from_slice(line("the last line says zebra").as_bytes());
    bytes.push(b'\n');
    (name.to_string(), bytes)
}

#[test]
fn a_session_file_of_100000_tiny_lines_is_read_and_the_good_line_at_its_end_is_still_found() {
    let mut matrix = Matrix::new("index of words, a file of tiny lines");
    let cells = [
        tiny("100,000 messages of one letter", |_| line("a"), 100_000),
        tiny("100,000 messages of one word each, every word another", |n| line(&format!("w{n}")), 100_000),
        tiny("100,000 lines of `{}`", |_| "{}".to_string(), 100_000),
        tiny("100,000 empty lines", |_| String::new(), 100_000),
        tiny("100,000 lines of one letter that is not JSON", |_| "x".to_string(), 100_000),
        tiny("100,000 lines that are cut at the open brace", |_| "{".to_string(), 100_000),
        tiny("100,000 messages of an array of nothing", |_| json!({"type": "user", "message": {"content": []}}).to_string(), 100_000),
        tiny("100,000 messages whose words are only a mark", |_| line("\u{301}"), 100_000),
    ];
    for (name, bytes) in cells {
        let size = bytes.len() as u64;
        matrix.cell(&name, size, || {
            let scratch = Scratch::new("index-tiny");
            scratch.create();
            let file = scratch.join("tiny.jsonl");
            std::fs::write(&file, &bytes).unwrap();
            let source = Source { product: Product::Claude, id: "tiny".into(), cwd: "/w".into(), title: "Tiny".into(), at: UNIX_EPOCH + Duration::from_secs(5), file };
            let at = scratch.join("data").join(FILE);
            let Refreshed::New(index) = refresh(&at, std::slice::from_ref(&source), 64 << 20, None) else { return Err("no index was made".into()) };
            if index.threads() != 1 || ids_found(&index, "zebra") != ["tiny"] {
                return Err(format!("the line that says zebra was not found: {} Threads, found in {:?}", index.threads(), ids_found(&index, "zebra")));
            }
            // What was saved is read back the same.
            let saved = Index::load(&at, 64 << 20).ok_or("the file that was saved is not read back")?;
            if ids_found(&saved, "zebra") != ["tiny"] || saved.messages() != index.messages() {
                return Err("the file that was saved says something else".into());
            }
            Ok(())
        });
    }
    matrix.end();
}

#[test]
fn an_index_file_of_100000_tiny_threads_is_read_back_whole_or_not_at_all() {
    let mut matrix = Matrix::new("index of words, a file of tiny threads");
    let records: Vec<Arc<Record>> = (0..100_000u64)
        .map(|n| {
            Arc::new(Record {
                product: Product::Claude,
                id: format!("s-{n}"),
                cwd: "/w".into(),
                title: "t".into(),
                at: n,
                file: PathBuf::from("/w/s.jsonl"),
                len: 1,
                stamp: 1,
                messages: Vec::new(),
            })
        })
        .collect();
    let good = Index::build(records).to_bytes();
    let mut cut_in_the_middle = good.clone();
    cut_in_the_middle.truncate(good.len() / 2);
    let mut one_letter_changed = good.clone();
    one_letter_changed[good.len() / 2] ^= 1;
    let mut count_too_big = good.clone();
    count_too_big[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    for (name, bytes, whole) in [
        ("the file as it was made", good.clone(), true),
        ("cut in the middle", cut_in_the_middle, false),
        ("one letter changed", one_letter_changed, false),
        ("a count of Threads that the file cannot hold", count_too_big, false),
    ] {
        let size = bytes.len() as u64;
        matrix.cell(name, size, || match (Index::from_bytes(&bytes), whole) {
            (Some(index), true) if index.threads() == 100_000 => Ok(()),
            (None, false) => Ok(()),
            (read, _) => Err(format!("read as {:?} Threads", read.map(|index| index.threads()))),
        });
    }
    matrix.end();
}
