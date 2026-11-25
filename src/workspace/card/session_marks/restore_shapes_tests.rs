//! The file of the marks (`session-marks.json`) as a build of another day wrote it (`night_restore_old_state`, fourth pass): the shape of the build that gave an archived session its time
//! (`79289c35`, 2026-10-19) and the shape that has the groups of the person's own (`f3cca5b6`, 2026-11-24), each made by hand from the struct of that commit and named by it; and the
//! file of a build that is newer than this one, which a change made here must not strip of what only that build knows.

use super::*;
use serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const OF_79289C35: &str = include_str!("fixtures/marks_79289c35.json");
const OF_F3CCA5B6: &str = include_str!("fixtures/marks_f3cca5b6.json");

const NOW: u64 = 1_764_000_000_000;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-marks-shapes-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `text` as the file of a folder of its own.
fn file_with(name: &str, text: &str) -> PathBuf {
    let path = folder(name).join(FILE);
    std::fs::write(&path, text).unwrap();
    path
}

fn written(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn worked_on(ms: u64) -> Option<SystemTime> {
    Some(UNIX_EPOCH + Duration::from_millis(ms))
}

#[test]
fn the_file_of_the_build_that_gave_an_archived_session_its_time_gives_its_names_pins_and_archived_sessions_back() {
    let path = file_with("79289c35", OF_79289C35);
    let marks = load(&path);
    assert_eq!(marks.len(), 3);
    assert_eq!((marks.name("claude:3f9a1c20-0000-4000-8000-000000000001"), marks.pinned("claude:3f9a1c20-0000-4000-8000-000000000001")), (Some("Fix the build"), true));
    assert!(marks.groups().is_empty() && marks.group_of("claude:3f9a1c20-0000-4000-8000-000000000001").is_none());
    let (timed, untimed) = ("codex:3f9a1c20-0000-4000-8000-000000000002", "claude:3f9a1c20-0000-4000-8000-000000000003");
    assert!(marks.archived(timed) && marks.archived(untimed));
    // Its agent worked on it after it was put away: it is back in the list. Before: it is in the fold.
    assert_eq!(marks.standing(timed, worked_on(1_760_000_200_000)), Standing::Back);
    assert_eq!(marks.standing(timed, worked_on(1_760_000_000_000)), Standing::Archived);
    // An entry that had no time never comes back by itself until it is given one.
    assert_eq!(marks.standing(untimed, worked_on(NOW)), Standing::Archived);
    // The next change writes the file in the shape it had: the time is given, and there is no key of groups where there are none.
    let (after, saved) = edit(&path, "claude:3f9a1c20-0000-4000-8000-000000000001", &Edit::Name(Some("Fix it".to_string())), NOW);
    assert!(saved.is_ok());
    assert_eq!(after.unwrap().name("claude:3f9a1c20-0000-4000-8000-000000000001"), Some("Fix it"));
    let file = written(&path);
    assert_eq!(file.as_object().unwrap().keys().collect::<Vec<_>>(), ["marks"]);
    assert_eq!(file["marks"][untimed]["hidden_at"], json!(NOW));
    assert_eq!(file["marks"][timed]["hidden_at"], json!(1_760_000_100_000_u64));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn the_file_that_has_the_groups_gives_its_groups_back_and_a_mark_of_a_group_that_is_gone_is_in_none() {
    let path = file_with("f3cca5b6", OF_F3CCA5B6);
    let marks = load(&path);
    assert_eq!(marks.len(), 4);
    assert_eq!(marks.groups().iter().map(|group| (group.id.as_str(), group.name.as_str())).collect::<Vec<_>>(), [("g-1", "Reviews"), ("g-2", "Later")]);
    assert_eq!(marks.group_of("claude:3f9a1c20-0000-4000-8000-000000000001").map(|group| group.name.as_str()), Some("Reviews"));
    assert_eq!(marks.group_of("droid:3f9a1c20-0000-4000-8000-000000000003").map(|group| group.name.as_str()), Some("Reviews"));
    assert_eq!(marks.name("droid:3f9a1c20-0000-4000-8000-000000000003"), Some("Docs"));
    // The group that was taken away by another window is the same as none, and the mark is not thrown away for it.
    assert!(marks.group_of("grok:3f9a1c20-0000-4000-8000-000000000004").is_none());
    let (_, saved) = edit(&path, "droid:3f9a1c20-0000-4000-8000-000000000003", &Edit::Pin(true), NOW);
    assert!(saved.is_ok());
    let file = written(&path);
    assert_eq!(file["groups"], serde_json::from_str::<Value>(OF_F3CCA5B6).unwrap()["groups"]);
    assert_eq!(file["marks"].as_object().unwrap().len(), 4);
    assert_eq!(file["marks"]["grok:3f9a1c20-0000-4000-8000-000000000004"]["group"], json!("g-gone"));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// What a newer build wrote: the marks and the groups as this build has them, with a word of its own in a mark, in a mark that has nothing else, in a group and in the file.
fn newer() -> Value {
    json!({
        "marks": {
            "claude:aaa": { "name": "Fix the build", "pinned": true, "group": "g-1", "at": 100, "colour": "coral", "notes": { "lines": [1, 2] } },
            "codex:bbb": { "at": 200, "colour": "teal" },
            "droid:ccc": { "hidden": true, "hidden_at": 300, "at": 300 }
        },
        "groups": [ { "id": "g-1", "name": "Reviews", "icon": "eye" } ],
        "views": { "open": ["g-1"] }
    })
}

#[test]
fn a_file_of_a_newer_build_shows_what_this_build_knows() {
    let path = file_with("newer-read", &newer().to_string());
    let marks = load(&path);
    assert_eq!(marks.len(), 3);
    assert_eq!((marks.name("claude:aaa"), marks.pinned("claude:aaa"), marks.archived("droid:ccc")), (Some("Fix the build"), true, true));
    assert_eq!(marks.group_of("claude:aaa").map(|group| group.name.as_str()), Some("Reviews"));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn the_next_change_writes_the_words_of_a_newer_build_back_where_they_were() {
    let path = file_with("newer-write", &newer().to_string());
    let (_, saved) = edit(&path, "claude:aaa", &Edit::Pin(false), 400);
    assert!(saved.is_ok());
    let file = written(&path);
    // The change itself is made.
    assert_eq!(file["marks"]["claude:aaa"]["at"], json!(400));
    assert!(file["marks"]["claude:aaa"].get("pinned").is_none());
    // And what only the newer build knows is where it was: in the mark that was changed, in the one that was not, in the group and in the file.
    assert_eq!(file["marks"]["claude:aaa"]["colour"], json!("coral"), "the word of the mark that was changed");
    assert_eq!(file["marks"]["claude:aaa"]["notes"], json!({ "lines": [1, 2] }), "the word that is a table");
    assert_eq!(file["marks"]["codex:bbb"], json!({ "at": 200, "colour": "teal" }), "the mark that was not changed");
    assert_eq!(file["marks"]["droid:ccc"], newer()["marks"]["droid:ccc"], "the archived mark with its time");
    assert_eq!(file["groups"], newer()["groups"], "the word of the group");
    assert_eq!(file["views"], json!({ "open": ["g-1"] }), "the word of the file");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_mark_that_has_nothing_but_a_word_of_a_newer_build_is_not_forgotten_when_its_pin_is_taken_off() {
    let path = file_with("newer-plain", &newer().to_string());
    let (marks, _) = edit(&path, "codex:bbb", &Edit::Pin(true), 500);
    assert!(marks.unwrap().pinned("codex:bbb"));
    let (marks, saved) = edit(&path, "codex:bbb", &Edit::Pin(false), 600);
    assert!(saved.is_ok() && !marks.unwrap().pinned("codex:bbb"));
    assert_eq!(written(&path)["marks"]["codex:bbb"], json!({ "at": 600, "colour": "teal" }), "the mark is no mark of nothing: a newer build keeps its colour in it");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_group_that_is_taken_away_leaves_the_words_of_a_newer_build_in_the_file() {
    let path = file_with("newer-group-gone", &newer().to_string());
    let (_, saved) = edit_all(&path, &[GroupEdit::Remove { id: "g-1".to_string() }], &[], 700);
    assert!(saved.is_ok());
    let file = written(&path);
    assert_eq!(file["groups"], Value::Null, "the group is gone");
    assert_eq!(file["marks"]["claude:aaa"]["colour"], json!("coral"));
    assert!(file["marks"]["claude:aaa"].get("group").is_none());
    assert_eq!(file["views"], json!({ "open": ["g-1"] }));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn the_words_of_a_newer_build_that_would_make_the_file_too_large_to_be_read_are_left_out_and_the_marks_stay() {
    // 450,000 small words in one mark: the file that a newer build wrote is far under the most that is read, and the same words written over lines are over it.
    let mut file = newer();
    file["marks"]["claude:aaa"]["notes"] = json!(vec![0; 450_000]);
    let text = file.to_string();
    assert!((text.len() as u64) < MOST_BYTES / 4, "the file is {} bytes", text.len());
    let path = file_with("newer-too-large", &text);
    assert_eq!(load(&path).len(), 3, "the file as the newer build wrote it");
    let (_, saved) = edit(&path, "claude:aaa", &Edit::Pin(false), 400);
    assert!(saved.is_ok());
    assert!(std::fs::metadata(&path).unwrap().len() <= MOST_BYTES, "the file that was written is more than the next read takes");
    let marks = load(&path);
    assert_eq!(marks.len(), 3, "the marks are gone from the list: the file that was written is not read");
    assert_eq!((marks.name("claude:aaa"), marks.pinned("claude:aaa")), (Some("Fix the build"), false));
    assert_eq!(marks.group_of("claude:aaa").map(|group| group.name.as_str()), Some("Reviews"));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
