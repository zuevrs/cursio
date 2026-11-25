//! The fourth pass of the audit `night_hostile_sessions`, for `Import Thread...` (`chat::thread_file`): the file that a person picks is one that anyone may have written, and
//! `read_file` is its one reader. Every cell is a file, read as the window reads it: it is a Thread with the rows that it says, or it is refused in words, and either way
//! the reader did not panic, did not hold more than three times the size of the file at once and did not take long. A file that is mended by one mutation or another is
//! read or refused, never both (`mutants`).
//!
//! The one known cost is the file that has as many entries as the most (`MOST_ENTRIES`), each of them as small as an entry can be: every entry is a row, a row costs hundreds of bytes whatever it says,
//! and the cell holds what the most of them hold. One entry more is refused before it is held (`TooMany`), which is what keeps a file of the most bytes that has only small ones from holding a thousand megabytes.

use super::thread_file::{MOST_BYTES, MOST_ENTRIES, Refused, Thread, read, read_file};
use crate::testkit::matrix::Matrix;
use crate::testkit::mutate;
use crate::testkit::scratch::Scratch;

/// A file as `Export Thread` writes it, with `entries` (the text between the brackets of the list) in it.
fn document(entries: &str) -> Vec<u8> {
    format!(r#"{{"kind":"cursio-thread","version":1,"agent":"Alpha","title":"Fix","entries":[{entries}]}}"#).into_bytes()
}

/// A file of `count` entries that are all `entry`.
fn repeated(entry: &str, count: usize) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(count * (entry.len() + 1) + 128);
    bytes.extend_from_slice(br#"{"kind":"cursio-thread","version":1,"agent":"Alpha","entries":["#);
    for at in 0..count {
        if at > 0 {
            bytes.push(b',');
        }
        bytes.extend_from_slice(entry.as_bytes());
    }
    bytes.extend_from_slice(b"]}");
    bytes
}

/// What a file must come to.
enum Expect {
    /// A Thread with this many rows.
    Rows(usize),
    /// Refused, by a refusal of which `fits` says yes.
    Refused(fn(&Refused) -> bool),
}

/// What the reader made of a file, told as a person is told, or an empty text when it was well made.
fn judge(read: Result<Thread, Refused>, expect: &Expect) -> Result<(), String> {
    match (read, expect) {
        (Ok(thread), Expect::Rows(rows)) if thread.rows.len() == *rows => Ok(()),
        (Ok(thread), Expect::Rows(rows)) => Err(format!("{} rows were read, {rows} were said", thread.rows.len())),
        (Ok(thread), Expect::Refused(_)) => Err(format!("a Thread of {} rows was read", thread.rows.len())),
        (Err(refused), Expect::Refused(fits)) if fits(&refused) && !refused.words().trim().is_empty() => Ok(()),
        (Err(refused), _) => Err(format!("refused with {refused:?}, which says {:?}", refused.words())),
    }
}

fn too_many(refused: &Refused) -> bool {
    *refused == Refused::TooMany
}

#[test]
fn a_file_that_is_picked_to_be_imported_is_a_thread_or_is_refused_in_words_whatever_it_is_made_of() {
    let thirty_two = usize::try_from(MOST_BYTES).expect("a size");
    let spaces_then_a_thread = {
        let mut bytes = document(r#"{"type":"said","text":"the last of the most"}"#);
        bytes.resize(thirty_two, b' ');
        bytes
    };
    let utf16 = {
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend(String::from_utf8(document(r#"{"type":"said","text":"hello"}"#)).unwrap().encode_utf16().flat_map(u16::to_le_bytes));
        bytes.resize(8 << 20, 0);
        bytes
    };
    let big_text = |letter: &str, count: usize| format!(r#"{{"type":"said","text":"{}"}}"#, letter.repeat(count));
    let deep = |open: &str, count: usize| {
        let mut text = String::from(r#"{"kind":"cursio-thread","version":1,"entries":"#);
        text.push_str(&open.repeat(count));
        text.into_bytes()
    };
    let same_key = {
        let mut text = String::from(r#"{"kind":"cursio-thread","version":1,"agent":"Alpha","entries":[{"type":"said","text":"x"}]"#);
        for at in 0..400_000 {
            text.push_str(&format!(r#","k{at}":1"#));
        }
        text.push('}');
        text.into_bytes()
    };
    let some_and_one_bad_at_the_end = {
        let mut text = String::new();
        for _ in 0..20_000 {
            text.push_str(r#"{"type":"said","text":"fine"},"#);
        }
        text.push_str(r#"{"type":"hologram"}"#);
        document(&text)
    };
    let answer = r#"{"type":"said","text":"a"}"#;
    // (what the file is, its bytes, what it must come to, how many times its size the cell may hold)
    let cells: Vec<(&str, Vec<u8>, Expect, u64)> = vec![
        ("a Thread as it is made", document(r#"{"type":"you","text":"hi"},{"type":"said","text":"hello"},{"type":"end","how":"fine"}"#), Expect::Rows(3), 3),
        ("the most entries, each an answer of one letter", repeated(answer, MOST_ENTRIES), Expect::Rows(MOST_ENTRIES), 30),
        ("one entry more than the most", repeated(answer, MOST_ENTRIES + 1), Expect::Refused(too_many), 3),
        ("400,000 answers of one letter", repeated(answer, 400_000), Expect::Refused(too_many), 3),
        ("400,000 calls of one letter", repeated(r#"{"type":"did","title":"a"}"#, 400_000), Expect::Refused(too_many), 3),
        ("400,000 notes of one letter", repeated(r#"{"type":"note","text":"a"}"#, 400_000), Expect::Refused(too_many), 3),
        ("400,000 ends of a turn", repeated(r#"{"type":"end","how":"fine"}"#, 400_000), Expect::Refused(too_many), 3),
        ("200,000 plans of one step", repeated(r#"{"type":"plan","steps":[{"what":"a"}]}"#, 200_000), Expect::Refused(too_many), 3),
        ("400,000 entries that say nothing", repeated(r#"{"type":"said","text":" "}"#, 400_000), Expect::Refused(too_many), 3),
        ("the most entries that say nothing", repeated(r#"{"type":"said","text":" "}"#, MOST_ENTRIES), Expect::Refused(|refused| *refused == Refused::Nothing), 30),
        ("an answer of 16 MiB", document(&big_text("a", 16 << 20)), Expect::Rows(1), 3),
        ("an answer of 16 MiB of letters that are written as six", document(&big_text("\\u0001", (16 << 20) / 6)), Expect::Rows(1), 3),
        ("a title of 16 MiB", format!(r#"{{"kind":"cursio-thread","version":1,"title":"{}","entries":[{{"type":"said","text":"x"}}]}}"#, "t".repeat(16 << 20)).into_bytes(), Expect::Rows(1), 3),
        ("20,000 answers and then an entry of a kind that is none", some_and_one_bad_at_the_end, Expect::Refused(|refused| matches!(refused, Refused::Damaged(_))), 3),
        ("a file of the most that is read, a Thread and then spaces", spaces_then_a_thread, Expect::Rows(1), 3),
        ("a list that opens a million brackets", deep("[", 1_000_000), Expect::Refused(|refused| matches!(refused, Refused::NotJson(_) | Refused::NotAThread)), 3),
        ("a list that opens a million braces", deep(r#"{"a":"#, 200_000), Expect::Refused(|refused| matches!(refused, Refused::NotJson(_) | Refused::NotAThread)), 3),
        ("400,000 keys that nothing asked for", same_key, Expect::Rows(1), 3),
        ("8 MiB of the byte that ends a text", vec![0u8; 8 << 20], Expect::Refused(|refused| matches!(refused, Refused::NotJson(_) | Refused::Unreadable(_))), 3),
        ("8 MiB of bytes that are no text", vec![0xffu8; 8 << 20], Expect::Refused(|refused| matches!(refused, Refused::Unreadable(_))), 3),
        ("a Thread written by an editor of UTF-16, 8 MiB", utf16, Expect::Refused(|refused| matches!(refused, Refused::Unreadable(_))), 3),
        ("a file of nothing", Vec::new(), Expect::Refused(|refused| matches!(refused, Refused::NotJson(_))), 3),
    ];
    let mut matrix = Matrix::new("a Thread to import");
    for (name, bytes, expect, times) in cells {
        let size = bytes.len() as u64;
        matrix.cell_costing(name, size, 1, times, || {
            let scratch = Scratch::new("thread-file-hostile");
            scratch.create();
            let file = scratch.join("thread.json");
            // The bytes stay where they are while the file is read: what is held is counted from before them, so the reader is held to what it holds above them.
            std::fs::write(&file, &bytes).map_err(|why| format!("the file was not written: {why}"))?;
            let read = read_file(&file);
            if let (Ok(thread), true) = (&read, name.starts_with("a title")) {
                if thread.title.chars().count() > 120 {
                    return Err(format!("a title of {} chars was kept", thread.title.chars().count()));
                }
            }
            judge(read, &expect)
        });
    }
    matrix.end();
}

#[test]
fn a_file_that_lists_more_entries_than_the_most_says_so_in_words_and_the_most_is_read() {
    let answer = r#"{"type":"said","text":"a"}"#;
    let text = |count: usize| String::from_utf8(repeated(answer, count)).unwrap();
    assert_eq!(read(&text(MOST_ENTRIES)).map(|thread| thread.rows.len()), Ok(MOST_ENTRIES));
    let refused = read(&text(MOST_ENTRIES + 1)).expect_err("one entry more than the most was read");
    assert_eq!(refused, Refused::TooMany);
    assert!(refused.words().contains(&MOST_ENTRIES.to_string()), "the words do not say how many: {:?}", refused.words());
    // An entry that cannot be read is told as that, wherever it stands, and a list that is too long to be read is told as too long even when what follows its most is no entry.
    let broken = format!(r#"{{"kind":"cursio-thread","version":1,"entries":[{}{{"type":"hologram"}}]}}"#, format!("{answer},").repeat(MOST_ENTRIES + 5));
    assert_eq!(read(&broken), Err(Refused::TooMany));
    let damaged = format!(r#"{{"kind":"cursio-thread","version":1,"entries":[{}{{"type":"hologram"}}]}}"#, format!("{answer},").repeat(3));
    assert!(matches!(read(&damaged), Err(Refused::Damaged(_))));
}

#[test]
fn a_thread_that_has_been_cut_or_changed_anywhere_is_read_or_refused_in_words_and_never_both() {
    let small = document(
        r#"{"type":"you","text":"hi","files":["/tmp/a.png"]},{"type":"said","text":"hello \u00e9 \ud83d\ude00"},{"type":"did","title":"ls -la","kind":"execute","state":"running"},{"type":"plan","steps":[{"what":"Build","status":"done"},{"what":"Ship"}]},{"type":"end","how":"failed","words":"it broke","secs":3},{"by":"Codex","type":"note","text":"gone","bad":true}"#,
    );
    let corpus = vec![small.clone(), document(r#"{"type":"said","text":"x"}"#), small.iter().copied().filter(|byte| *byte != b' ').collect()];
    let ran = mutate::run("a Thread to import", &corpus, 4_000, 7, |bytes| {
        let Ok(text) = std::str::from_utf8(bytes) else { return };
        match read(text) {
            Ok(thread) => {
                assert!(!thread.rows.is_empty(), "a Thread of no row: {}", mutate::show(bytes));
                assert!(thread.agent.chars().count() <= 120 && thread.title.chars().count() <= 120, "a name that was not cut: {}", mutate::show(bytes));
                assert!(thread.rows.iter().all(|(_, by)| by.chars().count() <= 120), "a name that was not cut: {}", mutate::show(bytes));
            }
            Err(refused) => assert!(!refused.words().trim().is_empty(), "a refusal that says nothing: {}", mutate::show(bytes)),
        }
    });
    assert!(ran >= 4_000, "{ran} mutants were read");
}
