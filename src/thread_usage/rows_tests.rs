//! A row of `thread-usage.json` that this build cannot read (it names an agent that only a newer build has a card for, or it is not the shape of a row) is the loss of that
//! row and not of the file: the rows around it are read, the file is not set aside for it, and the next record keeps them. The answer of a far computer is read the same way.

use super::*;
use crate::sessions::{Product, Usage};
use serde_json::json;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-thread-usage-rows-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn record(dir: &Path, session: &str) {
    let usage = Usage { fresh: 10, out: 1, cached: 0, ..Default::default() };
    record_in(dir, Product::Cursor, session, Path::new("/work"), None, usage, 0, &mut None, SystemTime::now());
}

/// The folder of a store that two sessions recorded (each has a record and a baseline), with rows that this build cannot read put between them in the records and in the
/// baselines: one of an agent that has no card here, one that is no object and one that lacks what a row has. It is how a file that a newer Cursio wrote reads to this one.
fn store_with_rows_that_cannot_be_read(name: &str) -> PathBuf {
    let dir = folder(name);
    record(&dir, "s1");
    record(&dir, "s2");
    let file = dir.join(FILE_NAME);
    let mut store: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    for list in ["records", "baselines"] {
        let rows = store[list].as_array_mut().unwrap();
        assert_eq!(rows.len(), 2, "{list}: the two sessions that were recorded");
        let mut other_agent = rows[0].clone();
        other_agent["product"] = json!("an-agent-of-a-newer-build");
        other_agent["session"] = json!("s-other-agent");
        let mut no_session = rows[0].clone();
        no_session.as_object_mut().unwrap().remove("session");
        rows.splice(1..1, [other_agent, json!(7), no_session]);
    }
    fs::write(&file, serde_json::to_vec(&store).unwrap()).unwrap();
    dir
}

fn sessions_of(rows: impl Iterator<Item = String>) -> Vec<String> {
    rows.collect()
}

#[test]
fn rows_that_cannot_be_read_are_left_out_and_the_rows_around_them_are_read() {
    let dir = store_with_rows_that_cannot_be_read("read");
    let store = load_in(&dir);
    assert_eq!(sessions_of(store.records.iter().map(|row| row.session.clone())), ["s1", "s2"], "the records that were read");
    assert_eq!(sessions_of(store.baselines.iter().map(|row| row.session.clone())), ["s1", "s2"], "the baselines that were read");
    // What reads the store for the Used block and for the Threads that were recorded sees the two sessions, and not an empty store.
    let roots = [PathBuf::from("/work")];
    let now = SystemTime::now();
    assert_eq!(used_in_dir(&dir, &roots, &HashSet::new(), now).len(), 2, "the Used block");
    assert_eq!(sessions_in_dir(&dir, &roots, now).len(), 2, "the recorded Threads");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rows_that_cannot_be_read_do_not_set_the_file_aside_and_the_next_record_keeps_the_rows_that_were_read() {
    let dir = store_with_rows_that_cannot_be_read("keep");
    record(&dir, "s3");
    assert!(!dir.join("thread-usage.json.bad").exists(), "a file with rows in it that this build reads is not set aside for the rows that it does not");
    let store = load_in(&dir);
    assert_eq!(sessions_of(store.records.iter().map(|row| row.session.clone())), ["s1", "s2", "s3"], "the records after the save");
    assert_eq!(sessions_of(store.baselines.iter().map(|row| row.session.clone())), ["s1", "s2", "s3"], "the baselines after the save");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_not_a_store_at_all_is_still_set_aside_whole() {
    // The rule that stays: it is for the file that nothing can be read from (cut, not JSON, or lists that are none), and a row is not a file.
    for (name, unread) in [("cut", "{\"records\": [{\"product\": \"cursor\", \"session\": \"s1\""), ("text", "not json at all"), ("lists", "{\"records\": {\"a\": 1}, \"baselines\": 3}")] {
        let dir = folder(&format!("aside-{name}"));
        fs::write(dir.join(FILE_NAME), unread).unwrap();
        record(&dir, "s9");
        assert_eq!(fs::read_to_string(dir.join("thread-usage.json.bad")).unwrap_or_default(), unread, "{name}: what could not be read was thrown away");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn what_a_far_computer_tells_of_the_usage_is_read_for_the_rows_that_this_build_can() {
    // A computer that runs a newer Cursio says what its agents used, and one of them is an agent that this build has no card for: the others are what the window shows.
    let row = |id: &str, product: &str| json!({"root": "/w/app", "product": product, "id": id, "secs_ago": 5, "usage": {"fresh": 1, "out": 2, "cached": 3}});
    let line = json!({"id": 9, "used": [row("a", "claude"), row("x", "an-agent-of-a-newer-build"), json!(null), row("b", "codex")]}).to_string();
    let told: crate::far::Told = serde_json::from_str(&line).expect("the answer is read, and not lost for one row");
    assert_eq!(sessions_of(told.used.iter().map(|row| row.id.clone())), ["a", "b"]);
    assert!(serde_json::from_str::<crate::far::Told>("{\"id\": 9, \"used\": 5}").is_err(), "a `used` that is no list is no answer");
}
