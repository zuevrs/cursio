//! The projects whose past sessions are folded to their line in the list at the side are kept in the layout (`State::past_folded`, `workspace/card/history_fold.rs`): written as their folders,
//! none written when none is folded, read as none from every layout that was written before it, a fold that was made in a copy of a project is the project's own, and a fold that cannot be read
//! costs the fold and nothing else of the layout. Each computer has a layout file of its own, so the same folder name on two computers is two folds.

use super::*;
use restore_state_tests::HISTORY;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-history-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // The folder as the disk spells it: `migrate_projects` reads a project by its real folder, so a fold that is written back by the same name must be given by it too.
    crate::os_fs::canonical(&dir).unwrap()
}

/// `text` as the layout file of a folder of its own, loaded the way the window loads it.
fn load(name: &str, text: &str) -> State {
    let path = folder(name).join("state.json");
    std::fs::write(&path, text).unwrap();
    State::load_from(&path)
}

#[test]
fn a_layout_from_before_the_fold_reads_with_nothing_folded() {
    for (commit, text) in HISTORY {
        assert!(!text.contains("past_folded"), "{commit} is a layout of before the fold");
        let state = load(&format!("old-{commit}"), text);
        assert!(state.past_folded.is_empty(), "{commit}: {:?}", state.past_folded);
    }
}

#[test]
fn a_fold_is_written_as_its_folder_and_a_layout_with_none_writes_no_key() {
    let folded = State { past_folded: vec!["/Users/me/code/app".into(), "/Users/me/code/other".into()], ..State::default() };
    let text = serde_json::to_string(&folded).unwrap();
    assert!(text.contains(r#""past_folded":["/Users/me/code/app","/Users/me/code/other"]"#), "{text}");
    assert_eq!(serde_json::from_str::<State>(&text).unwrap().past_folded, folded.past_folded);
    assert!(!serde_json::to_string(&State::default()).unwrap().contains("past_folded"), "a layout that never had a fold is the same file as before");
    assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().past_folded.is_empty());
}

#[test]
fn a_fold_survives_a_save_and_a_load_without_a_tab_of_the_project() {
    let dir = folder("round-trip");
    let (app, other) = (dir.join("app"), dir.join("other"));
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let path = dir.join("state.json");
    State { past_folded: vec![app.clone(), other.clone()], ..State::default() }.save_to(&path).unwrap();
    assert_eq!(State::load_from(&path).past_folded, vec![app, other]);
}

#[test]
fn a_fold_that_was_made_in_a_copy_of_a_project_is_the_fold_of_the_project() {
    let tmp = std::env::temp_dir().join(format!("cursio-history-copy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let repo = tmp.join("app");
    let live_copy = tmp.join("custom-wt/feat-a");
    std::fs::create_dir_all(repo.join(".git/worktrees/feat-a")).unwrap();
    std::fs::create_dir_all(&live_copy).unwrap();
    std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(live_copy.join(".git"), format!("gitdir: {}\n", repo.join(".git/worktrees/feat-a").display())).unwrap();
    std::fs::write(repo.join(".git/worktrees/feat-a/commondir"), "../..\n").unwrap();
    std::fs::write(repo.join(".git/worktrees/feat-a/HEAD"), "ref: refs/heads/feat-a\n").unwrap();
    let home = tmp.join("home");
    std::fs::create_dir_all(&home).unwrap();

    let mut state = State { past_folded: vec![live_copy, repo.clone()], ..State::default() };
    state.migrate_projects(Some(&home));
    assert_eq!(state.past_folded.len(), 1, "{:?}", state.past_folded);
    assert!(crate::projects::same_folder(&state.past_folded[0], &repo), "{:?}", state.past_folded);
}

#[test]
fn a_fold_that_cannot_be_read_costs_the_fold_and_nothing_else() {
    for (name, bad) in [("numbers", r#"[5, null, true]"#), ("an object", r#"{"app": true}"#), ("a word", r#""/Users/me/code/app""#), ("a number", "7")] {
        let text = format!(r#"{{"server_id":7,"active":0,"tabs":[],"font_size":15.0,"past_folded":{bad}}}"#);
        let state = load(&format!("bad-{}", name.replace(' ', "-")), &text);
        assert!(state.past_folded.is_empty(), "{name}: {:?}", state.past_folded);
        assert_eq!(state.font_size, Some(15.0), "{name}: the rest of the layout is kept");
    }
}

#[test]
fn a_fold_with_hostile_folders_is_kept_as_written_and_nothing_breaks() {
    let hostile: Vec<PathBuf> = vec![
        "".into(),
        "/".into(),
        "relative/path".into(),
        "/with space/and\ttab".into(),
        "/emoji/\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}".into(),
        "/quote\"/back\\slash".into(),
        format!("/{}", "long/".repeat(2_000)).into(),
    ];
    let text = serde_json::to_string(&State { past_folded: hostile.clone(), ..State::default() }).unwrap();
    assert_eq!(serde_json::from_str::<State>(&text).unwrap().past_folded, hostile);
}

#[test]
fn every_computer_keeps_its_folds_in_a_layout_of_its_own() {
    // The same folder name on two computers is two projects, and a fold of one is no fold of the other: their layouts are different files, and neither is this Mac's.
    let (here, work, home) = (state_path_for(None), state_path_for(Some("work")), state_path_for(Some("home")));
    assert_ne!(work, home);
    assert_ne!(work, here);
    assert_ne!(home, here);
    // Two names that differ only in the characters a file name cannot hold do not share a file either.
    assert_ne!(state_path_for(Some("a b")), state_path_for(Some("a_b")));
}
