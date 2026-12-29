//! The time that each message says it was said (`Said::at`): read from the line of each of the four files as the preview of a Thread under a row reads it, none for a line that says none
//! or says what does not read, kept in the file of the index, and handed to the hit. A time is never made up for a message that has none.

use super::*;
use serde_json::json;
use std::io::Write as _;

/// 2026-12-10 10:00:00 UTC, in seconds after 1970.
const TEN: u32 = 1_796_896_800;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-session-times-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_lines(path: &Path, lines: &[Value]) {
    let mut file = File::create(path).unwrap();
    for line in lines {
        writeln!(file, "{line}").unwrap();
    }
}

fn times(messages: &[Said]) -> Vec<Option<u32>> {
    messages.iter().map(|said| said.at.map(NonZeroU32::get)).collect()
}

#[test]
fn claude_and_codex_give_a_message_the_time_of_its_line() {
    let dir = folder("claude-codex");
    let claude = dir.join("claude.jsonl");
    write_lines(
        &claude,
        &[
            json!({"type": "user", "timestamp": "2026-12-10T10:00:00.000Z", "message": {"role": "user", "content": "warm the cache"}}),
            json!({"type": "assistant", "timestamp": "2026-12-10T10:00:05.250Z", "message": {"role": "assistant", "content": [{"type": "text", "text": "It is warm."}]}}),
            json!({"type": "user", "message": {"role": "user", "content": "a line with no time"}}),
            json!({"type": "user", "timestamp": "not a time", "message": {"role": "user", "content": "a time that does not read"}}),
            json!({"type": "user", "timestamp": "1969-12-31T23:59:59.000Z", "message": {"role": "user", "content": "before 1970"}}),
        ],
    );
    let said = read_messages(Product::Claude, &claude).unwrap();
    assert_eq!(times(&said), vec![Some(TEN), Some(TEN + 5), None, None, None]);

    let codex = dir.join("rollout.jsonl");
    write_lines(
        &codex,
        &[
            json!({"type": "session_meta", "payload": {"id": "c1", "cwd": "/w"}}),
            json!({"type": "response_item", "timestamp": "2026-12-10T10:00:00.000Z", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "first ask"}]}}),
            json!({"type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "the answer"}]}}),
        ],
    );
    let said = read_messages(Product::Codex, &codex).unwrap();
    assert_eq!(times(&said), vec![Some(TEN), None], "the answer has no time of its own and is not given its neighbour's");
}

#[test]
fn omp_and_pi_give_a_message_its_own_time_before_the_time_of_its_line() {
    let dir = folder("omp");
    let file = dir.join("omp.jsonl");
    write_lines(
        &file,
        &[
            json!({"type": "message", "timestamp": "2026-12-10T10:00:00.000Z", "message": {"role": "user", "content": "hello omp", "timestamp": 1_796_896_803_456u64}}),
            json!({"type": "message", "timestamp": "2026-12-10T10:00:09.000Z", "message": {"role": "assistant", "content": [{"type": "text", "text": "hi there"}]}}),
            json!({"type": "message", "message": {"role": "user", "content": "no time at all"}}),
        ],
    );
    for product in [Product::Omp, Product::Pi] {
        let said = read_messages(product, &file).unwrap();
        assert_eq!(times(&said), vec![Some(TEN + 3), Some(TEN + 9), None], "{product:?}");
    }
}

#[test]
fn a_time_that_a_second_count_of_32_bits_does_not_hold_is_no_time() {
    assert_eq!(seconds_of(Some(1_796_896_800_999)).map(NonZeroU32::get), Some(TEN));
    assert_eq!(seconds_of(Some(0)), None);
    assert_eq!(seconds_of(Some(999)), None, "under the first second of 1970");
    assert_eq!(seconds_of(None), None);
    assert_eq!(seconds_of(Some(u64::MAX)), None);
    assert_eq!(seconds_of(Some(5_000_000_000_000)), None, "the year 2128 is past what is kept");
}

fn two_threads() -> Index {
    let thread = |id: &str, at: u64, messages: Vec<Said>| {
        Arc::new(Record { product: Product::Claude, id: id.to_string(), cwd: "/work/app".to_string(), title: String::new(), at, file: std::env::current_exe().unwrap(), len: 3, stamp: 4, messages })
    };
    Index::build(vec![
        thread("a", 2_000, vec![Said { who: Who::You, at: NonZeroU32::new(TEN), text: "warm the cache".into() }, Said { who: Who::Agent, at: None, text: "the cache is warm".into() }]),
        thread("b", 1_000, vec![Said { who: Who::You, at: NonZeroU32::new(TEN + 1), text: "clear the cache".into() }]),
    ])
}

#[test]
fn the_time_of_a_message_is_in_the_file_of_the_index_and_a_message_without_one_stays_without() {
    let index = two_threads();
    let back = Index::from_bytes(&index.to_bytes()).expect("the bytes of an index");
    let times_of = |index: &Index| index.records.iter().flat_map(|record| times(&record.messages)).collect::<Vec<_>>();
    assert_eq!(times_of(&back), vec![Some(TEN), None, Some(TEN + 1)]);
    assert_eq!(times_of(&back), times_of(&index));
}

#[test]
fn a_file_of_the_version_that_kept_no_times_is_not_read() {
    let mut bytes = two_threads().to_bytes();
    // The sum is of everything before it: mend it, so that it is the mark of the file that says no.
    bytes[..8].copy_from_slice(b"CTWIDX01");
    let body = bytes.len() - 8;
    let sum = checksum(&bytes[..body]).to_le_bytes();
    bytes[body..].copy_from_slice(&sum);
    assert!(Index::from_bytes(&bytes).is_none());
}

#[test]
fn a_hit_carries_the_time_the_place_and_the_look_of_its_message() {
    let index = two_threads();
    let found = index.search_beyond(&Words::parse("cache").unwrap(), 8, &[], &[]);
    let hit = &found.hits[0];
    assert_eq!((hit.id.as_str(), hit.place, hit.said_at), ("a", 0, Some(u64::from(TEN))));
    assert_eq!(hit.seen, (3, 4));
    assert_eq!(hit.anchor, anchor_of("warm the cache"));
    let second = Words::parse("warm").unwrap();
    let found = index.search_beyond(&second, 8, &[], &[]);
    assert_eq!((found.hits[0].place, found.hits[0].nth), (0, 0));
    // The message that has no time says none: not the time of its Thread (2000) and not now.
    let found = index.search_beyond(&Words::parse("is warm").unwrap(), 8, &[], &[]);
    assert_eq!((found.hits[0].who, found.hits[0].said_at), (Who::Agent, None));
}

#[test]
fn the_same_letters_in_other_case_and_spacing_are_one_anchor_and_other_letters_are_not() {
    assert_eq!(anchor_of("Warm the   cache!"), anchor_of("  warm THE cache"));
    assert_ne!(anchor_of("warm the cache"), anchor_of("clear the cache"));
    // What is said past the first letters does not tell two messages apart: the number stays the same for a message that grows at its end.
    let head = "a".repeat(ANCHOR_LETTERS);
    assert_eq!(anchor_of(&head), anchor_of(&format!("{head} and more")));
}
