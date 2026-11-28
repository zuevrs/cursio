//! The sessions whose talk the rows of a file carry (`Kept::carried`, `fix_continued_session_offered_1128`): a Thread that went on from them has what they said, so
//! the lists of earlier sessions leave them out while it is open. They are filed with the rows, read back oldest first, and only ids that can be one are kept.

use super::*;
use crate::testkit::scratch::Scratch;

fn rows() -> Vec<(Item, String)> {
    vec![
        (Item::User { text: "what is two plus two".to_string(), queued: false, files: Vec::new() }, "omp".to_string()),
        (Item::Said("Four.".to_string()), "omp".to_string()),
        (Item::Note { text: format!("{}Antigravity", crate::handoff::CONTINUED), bad: false }, "omp".to_string()),
    ]
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|id| id.to_string()).collect()
}

#[test]
fn the_sessions_that_the_rows_carry_are_filed_with_them_and_read_back_oldest_first() {
    let scratch = Scratch::new("kept-carried");
    let folder = scratch.create();
    let kept = Kept { rows: rows(), carried: ids(&["01a22245-aaaa", "second_hop"]), ..Kept::default() };
    save_in(folder, "carried-new", &kept, MOST_FILES).unwrap();
    assert_eq!(load_in(folder, "carried-new").map(|read| read.carried), Some(ids(&["01a22245-aaaa", "second_hop"])));
}

#[test]
fn a_file_with_none_reads_as_none_and_says_nothing_of_them() {
    let scratch = Scratch::new("kept-carried-none");
    let folder = scratch.create();
    // The session's own name is in the file, so it must not hold the word that the test looks for.
    save_in(folder, "plain-1", &Kept { rows: rows(), ..Kept::default() }, MOST_FILES).unwrap();
    let text = std::fs::read_to_string(folder.join("plain-1.json")).unwrap();
    assert!(!text.contains("carried"), "a file of a Thread that went on from nothing is the file of the build before: {text}");
    assert_eq!(load_in(folder, "plain-1").map(|read| read.carried), Some(Vec::new()));
}

#[test]
fn ids_that_cannot_be_ids_are_left_out_each_one_stays_once_and_the_newest_are_kept() {
    let long = "x".repeat(201);
    let bad = ids(&["a", "a", "-x", "b c", "../d", "", long.as_str(), "ok-1", "a"]);
    assert_eq!(clean_carried(&bad), ids(&["a", "ok-1"]));
    let many: Vec<String> = (0..MOST_CARRIED + 6).map(|n| format!("s{n}")).collect();
    let kept = clean_carried(&many);
    assert_eq!(kept.len(), MOST_CARRIED);
    assert_eq!(kept.first().map(String::as_str), Some("s6"), "the oldest go");
    assert_eq!(kept.last(), many.last());
}

#[test]
fn a_file_that_says_hostile_things_gives_back_only_ids_and_still_gives_its_rows() {
    let scratch = Scratch::new("kept-carried-hostile");
    let folder = scratch.create();
    let kept = Kept { rows: rows(), carried: ids(&["good-1"]), ..Kept::default() };
    save_in(folder, "carried-hostile", &kept, MOST_FILES).unwrap();
    let path = folder.join("carried-hostile.json");
    let mut value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    value["carried"] = serde_json::json!(["good-1", "../../etc/x", "a b", "good-1", "-flag", "good-2"]);
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    let read = load_in(folder, "carried-hostile").expect("the rows are still there");
    assert_eq!(read.carried, ids(&["good-1", "good-2"]));
    assert_eq!(read.rows.len(), 3);
}

#[test]
fn the_cap_of_the_rows_keeps_the_sessions_they_carry() {
    let many: Vec<(Item, String)> = (0..10).map(|n| (Item::Said(format!("row {n}")), "omp".to_string())).collect();
    let kept = Kept { rows: many, carried: ids(&["old-a"]), ..Kept::default() };
    assert_eq!(kept.capped_to(3, MOST_BYTES).carried, ids(&["old-a"]));
}
