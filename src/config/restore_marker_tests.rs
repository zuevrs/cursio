//! The mark that a start leaves in the layout file until a save takes it off (`State::restoring`), and what the next start does with it: a start that was cut short
//! once (a kill, a power cut, a crash in the first moments) restores the layout again, and only a second one in a row is a loop that sets it aside.

use super::*;

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-restore-marker-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn layout(server_id: u64) -> State {
    State { server_id, ..State::default() }
}

/// How many marks the file holds now, as the next start would read them.
fn marks_on_disk(path: &std::path::Path) -> u32 {
    let text = std::fs::read_to_string(path).unwrap();
    serde_json::from_str::<State>(&text).unwrap().restoring
}

#[test]
fn a_layout_that_was_begun_and_not_saved_over_once_is_restored_again() {
    let dir = folder("once");
    let (path, bad) = (dir.join("state.json"), dir.join("state.json.bad"));
    layout(41).save_to(&path).unwrap();
    assert_eq!(State::load_from(&path).server_id, 41);
    assert_eq!(marks_on_disk(&path), 1, "the start says that it began");
    // The window is killed before it saves: the next start finds the mark, and the layout is whole.
    let again = State::load_from(&path);
    assert_eq!(again.server_id, 41, "a start that was cut short once left the layout as it was");
    assert_eq!(again.restoring, 0, "what a window holds in memory carries no mark, or its next save would write one");
    assert!(path.exists() && !bad.exists(), "nothing was set aside");
    assert_eq!(marks_on_disk(&path), 2, "and the file says that two starts in a row did not finish");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_start_after_two_that_did_not_finish_sets_the_layout_aside_whole() {
    let dir = folder("loop");
    let (path, bad) = (dir.join("state.json"), dir.join("state.json.bad"));
    layout(42).save_to(&path).unwrap();
    for _ in 0..RESTORES_IN_A_ROW {
        assert_eq!(State::load_from(&path).server_id, 42);
    }
    assert_eq!(State::load_from(&path), State::default(), "the layout that two starts could not get through begins nothing");
    assert!(!path.exists() && bad.exists(), "it is kept beside the file, and the path is free for the next one");
    assert_eq!(serde_json::from_str::<State>(&std::fs::read_to_string(&bad).unwrap()).unwrap().server_id, 42, "whole");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_save_takes_the_marks_off_and_the_count_begins_again() {
    let dir = folder("save");
    let path = dir.join("state.json");
    layout(43).save_to(&path).unwrap();
    for _ in 0..RESTORES_IN_A_ROW {
        assert_eq!(State::load_from(&path).server_id, 43);
    }
    // The window that began last got as far as a save.
    layout(43).save_to(&path).unwrap();
    assert_eq!(marks_on_disk(&path), 0);
    assert_eq!(State::load_from(&path).server_id, 43);
    assert_eq!(State::load_from(&path).server_id, 43, "one start cut short is still no loop after a save in between");
    let _ = std::fs::remove_dir_all(&dir);
}
