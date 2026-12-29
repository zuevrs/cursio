//! The fourth pass of the audit `night_hostile_sessions`: one session that two files tell of (the same id in two folders of one agent's files: a session that was gone back to from a copy of
//! the project, or a file that was copied beside the first), as one Thread of the index of words, and the index that an earlier build saved with the session twice made one by the next look.

use super::*;
use crate::testkit::scratch::Scratch;
use serde_json::json;
use std::time::Duration;

fn line(text: &str) -> String {
    json!({"type": "user", "message": {"content": text}}).to_string()
}

/// A session of the Claude Code kind in a file `name` of the folder `dir`, last written `at` seconds after the start of time.
fn source_in(dir: &Path, name: &str, id: &str, at: u64, text: &str) -> Source {
    std::fs::create_dir_all(dir).unwrap();
    let file = dir.join(name);
    std::fs::write(&file, format!("{}\n", line(text))).unwrap();
    Source { product: Product::Claude, id: id.to_string(), cwd: "/w".into(), title: format!("Thread {id}"), at: UNIX_EPOCH + Duration::from_secs(at), file }
}

fn ids_found(index: &Index, query: &str) -> Vec<String> {
    index.search(&Words::parse(query).expect("a word"), 50).hits.into_iter().map(|hit| hit.id).collect()
}

#[test]
fn one_session_that_two_files_tell_of_is_one_thread_and_the_next_look_has_nothing_to_do() {
    let scratch = Scratch::new("index-twice");
    scratch.create();
    let sources = [
        source_in(&scratch.join("a"), "same.jsonl", "same", 2_000, "the older copy says lockfile"),
        source_in(&scratch.join("b"), "same.jsonl", "same", 3_000, "the newer copy says lockfile too"),
        source_in(&scratch.join("a"), "other.jsonl", "other", 1_000, "lockfile in another Thread"),
    ];
    let at = scratch.join("data").join(FILE);
    let Refreshed::New(first) = refresh(&at, &sources, 8 << 20, None) else { panic!("the first look builds the index") };
    assert_eq!(first.threads(), 2, "a session is one Thread whatever the number of files that tell of it");
    assert_eq!(ids_found(&first, "lockfile"), ["same", "other"], "each Thread is found once");
    let hit = first.search(&Words::parse("lockfile").unwrap(), 8).hits.remove(0);
    assert_eq!(hit.file, sources[1].file, "the copy that was written last is the one that is read");
    assert!(
        matches!(refresh(&at, &sources, 8 << 20, Some(&first)), Refreshed::Same),
        "nothing changed since the last look: no file is read again and none is written"
    );
    assert!(matches!(refresh(&at, &sources, 8 << 20, None), Refreshed::Same), "the same from the file that was saved");
}

#[test]
fn a_copy_that_is_gone_leaves_the_session_to_the_copy_that_is_not() {
    let scratch = Scratch::new("index-twice-gone");
    scratch.create();
    let newer = source_in(&scratch.join("b"), "same.jsonl", "same", 3_000, "the newer copy says lockfile");
    let older = source_in(&scratch.join("a"), "same.jsonl", "same", 2_000, "the older copy says lockfile");
    std::fs::remove_file(&newer.file).unwrap();
    let at = scratch.join("data").join(FILE);
    let Refreshed::New(index) = refresh(&at, &[newer, older.clone()], 8 << 20, None) else { panic!("the look builds the index") };
    assert_eq!(index.threads(), 1, "the session is told of by the file that is there");
    assert_eq!(index.search(&Words::parse("lockfile").unwrap(), 8).hits.remove(0).file, older.file);
}

#[test]
fn an_index_that_an_earlier_build_saved_with_one_session_twice_is_made_one_thread_by_the_next_look_and_stays_so() {
    let scratch = Scratch::new("index-twice-saved");
    scratch.create();
    let sources = [
        source_in(&scratch.join("a"), "same.jsonl", "same", 2_000, "the older copy says lockfile"),
        source_in(&scratch.join("b"), "same.jsonl", "same", 3_000, "the newer copy says lockfile too"),
    ];
    let record = |source: &Source| {
        let messages = read_messages(source.product, &source.file).unwrap();
        let meta = std::fs::metadata(&source.file).unwrap();
        Arc::new(Record {
            product: source.product,
            id: source.id.clone(),
            cwd: source.cwd.clone(),
            title: source.title.clone(),
            at: seconds(source.at),
            file: source.file.clone(),
            len: meta.len(),
            stamp: stamp_of(&meta),
            messages,
        })
    };
    let two = Index::build(sources.iter().map(record).collect());
    assert_eq!(two.threads(), 2, "the index as the earlier build made it");
    let at = scratch.join("data").join(FILE);
    two.save(&at).unwrap();
    let Refreshed::New(now) = refresh(&at, &sources, 8 << 20, None) else { panic!("the index that has a session twice is made again") };
    assert_eq!(now.threads(), 1);
    assert!(matches!(refresh(&at, &sources, 8 << 20, None), Refreshed::Same), "and it stays what it was made");
}
