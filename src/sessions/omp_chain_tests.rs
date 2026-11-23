//! omp 19 writes a conversation on in a NEW file when the file it was in is held by another program: the new file has the same entries and a header that says
//! `continuationOf` the old one. The list of sessions has ONE row for such a conversation, the newest file's, with its title and its time (his A1061d: a Thread
//! that went on in a second file showed beside the first as two rows of one talk). A copy that Cursio makes for a fork or a side says `parentSession` and is a
//! conversation of its own: both stay listed.

use super::project_bound_tests::write;
use super::*;
use crate::testkit::home::ThrowawayHome;

/// A session of omp in the folder `-` of `sessions` (omp's name for the home folder), begun in `cwd`, as omp 19 writes one: a `title` record, then the `session` header with
/// what `extra` adds to it, then what was asked. Last written `age` seconds before `now`.
fn omp_file(sessions: &Path, id: &str, title: &str, extra: &str, cwd: &Path, age: u64, now: SystemTime) {
    let cwd = serde_json::to_string(&cwd.display().to_string()).unwrap();
    let lines = [
        format!(r#"{{"type":"title","v":1,"title":"{title}","source":"auto"}}"#),
        format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-11-22T10:00:00Z","cwd":{cwd}{extra}}}"#),
        format!(r#"{{"type":"message","id":"m1","message":{{"role":"user","content":[{{"type":"text","text":"asked in {id}"}}]}}}}"#),
    ];
    write(&sessions.join("-").join(format!("2026-11-22T10-00-00-000Z_{id}.jsonl")), &lines, age, now);
}

fn continuing(id: &str) -> String {
    format!(r#","continuationOf":"{id}","parentSession":"/home/p/.omp/agent/sessions/-/2026-11-22T10-00-00-000Z_{id}.jsonl""#)
}

fn listed(root: &Path, homes: &Homes, now: SystemTime) -> Vec<Past> {
    earlier_listed(root, homes, 50, now)
}

#[test]
fn a_conversation_that_went_on_in_a_new_file_is_one_row_with_the_newest_files_title_and_time() {
    let home = ThrowawayHome::new("omp-chain-one-row");
    let homes = Homes::of(home.path(), None, None, None, None);
    let (now, sessions) = (SystemTime::now(), homes.omp.join("sessions"));
    omp_file(&sessions, "c1", "First title", "", home.path(), 900, now);
    omp_file(&sessions, "c2", "Second title", &continuing("c1"), home.path(), 300, now);
    omp_file(&sessions, "other", "Another talk", "", home.path(), 600, now);

    let rows = listed(home.path(), &homes, now);
    assert_eq!(rows.iter().map(|past| past.id.as_str()).collect::<Vec<_>>(), ["c2", "other"], "one row for the conversation, in the place of its newest file: {rows:?}");
    assert_eq!(rows[0].title, "Second title", "its title is the newest file's");
    assert!(rows[0].at > now - Duration::from_secs(400), "and its time is the newest file's: {:?}", rows[0].at);
}

#[test]
fn a_conversation_that_went_on_twice_is_one_row_at_its_third_file() {
    let home = ThrowawayHome::new("omp-chain-three");
    let homes = Homes::of(home.path(), None, None, None, None);
    let (now, sessions) = (SystemTime::now(), homes.omp.join("sessions"));
    omp_file(&sessions, "t1", "A", "", home.path(), 900, now);
    omp_file(&sessions, "t2", "B", &continuing("t1"), home.path(), 500, now);
    omp_file(&sessions, "t3", "C", &continuing("t2"), home.path(), 100, now);
    let rows = listed(home.path(), &homes, now);
    assert_eq!(rows.iter().map(|past| past.id.as_str()).collect::<Vec<_>>(), ["t3"], "{rows:?}");
}

#[test]
fn the_older_file_of_a_conversation_that_is_being_written_to_is_no_row_either() {
    let home = ThrowawayHome::new("omp-chain-live");
    let homes = Homes::of(home.path(), None, None, None, None);
    let (now, sessions) = (SystemTime::now(), homes.omp.join("sessions"));
    omp_file(&sessions, "l1", "Old file", "", home.path(), 900, now);
    // The newest file is being written to this moment: it is a running session, which the list shows in its own place, and the older file is not its twin.
    omp_file(&sessions, "l2", "New file", &continuing("l1"), home.path(), 1, now);
    assert_eq!(listed(home.path(), &homes, now), Vec::<Past>::new(), "the running conversation is not listed as an earlier one in its older file");
}

#[test]
fn a_copy_that_cursio_made_for_a_fork_or_a_side_is_a_conversation_of_its_own() {
    let home = ThrowawayHome::new("omp-chain-copy");
    let homes = Homes::of(home.path(), None, None, None, None);
    let (now, sessions) = (SystemTime::now(), homes.omp.join("sessions"));
    omp_file(&sessions, "f1", "The original", "", home.path(), 900, now);
    omp_file(&sessions, "f2", "The fork", r#","parentSession":"/home/p/.omp/agent/sessions/-/2026-11-22T10-00-00-000Z_f1.jsonl""#, home.path(), 300, now);
    let rows = listed(home.path(), &homes, now);
    assert_eq!(rows.iter().map(|past| past.id.as_str()).collect::<Vec<_>>(), ["f2", "f1"], "a `parentSession` is no `continuationOf`: both stay: {rows:?}");
}

#[test]
fn a_header_that_names_a_file_that_is_not_there_hides_nothing() {
    let home = ThrowawayHome::new("omp-chain-orphan");
    let homes = Homes::of(home.path(), None, None, None, None);
    let (now, sessions) = (SystemTime::now(), homes.omp.join("sessions"));
    omp_file(&sessions, "n1", "Goes on a file that was deleted", &continuing("gone"), home.path(), 300, now);
    omp_file(&sessions, "n2", "Alone", "", home.path(), 600, now);
    let rows = listed(home.path(), &homes, now);
    assert_eq!(rows.iter().map(|past| past.id.as_str()).collect::<Vec<_>>(), ["n1", "n2"], "{rows:?}");
}
