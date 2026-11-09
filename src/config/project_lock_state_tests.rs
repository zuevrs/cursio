//! The projects that are locked are kept in the layout (`b252`, `workspace/project_lock.rs`): written as their folders, none written when
//! none is locked, read as none from every layout that was written before the lock, and a lock that was set in a copy of a project is
//! the lock of the project itself. A lock that cannot be read costs the lock and nothing else of the layout.

use super::*;
use restore_state_tests::HISTORY;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-lock-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // The folder as the disk spells it (a Mac's temporary folder is a link, `/var` for `/private/var`): `migrate_projects` reads a project
    // by its real folder, so a lock that is written back by the same name must be given by it too.
    crate::os_fs::canonical(&dir).unwrap()
}

/// `text` as the layout file of a folder of its own, loaded the way the window loads it.
fn load(name: &str, text: &str) -> State {
    let path = folder(name).join("state.json");
    std::fs::write(&path, text).unwrap();
    State::load_from(&path)
}

#[test]
fn a_layout_from_before_the_lock_reads_with_nothing_locked() {
    // The fixture the task names, the layout of commit 85c60ca7, and then every shape that `state.json` had since the first commit.
    let old = include_str!("fixtures/state_85c60ca7.json");
    assert!(!old.contains("locked"), "the fixture is a layout of before the lock");
    assert!(load("old-85c60ca7", old).locked.is_empty());
    for (commit, text) in HISTORY {
        assert!(!text.contains("\"locked\""), "{commit} is a layout of before the lock");
        let state = load(&format!("old-{commit}"), text);
        assert!(state.locked.is_empty(), "{commit}: {:?}", state.locked);
    }
}

#[test]
fn a_lock_is_written_as_its_folder_and_a_layout_with_none_writes_no_key() {
    let locked = State { locked: vec!["/Users/me/code/app".into(), "/Users/me/code/other".into()], ..State::default() };
    let text = serde_json::to_string(&locked).unwrap();
    assert!(text.contains(r#""locked":["/Users/me/code/app","/Users/me/code/other"]"#), "{text}");
    assert_eq!(serde_json::from_str::<State>(&text).unwrap().locked, locked.locked);
    // None locked is not written: a layout that never had a lock is the same file as before.
    assert!(!serde_json::to_string(&State::default()).unwrap().contains("locked"));
    assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().locked.is_empty());
}

#[test]
fn a_lock_survives_a_save_and_a_load_and_is_kept_without_a_tab_of_the_project() {
    let dir = folder("round-trip");
    let (app, other) = (dir.join("app"), dir.join("other"));
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let path = dir.join("state.json");
    // No tab of either project is in the layout: the lock is the project's, not a tab's.
    State { locked: vec![app.clone(), other.clone()], ..State::default() }.save_to(&path).unwrap();
    assert_eq!(State::load_from(&path).locked, vec![app, other]);
}

#[test]
fn a_lock_that_was_set_in_a_copy_of_a_project_is_the_lock_of_the_project() {
    let tmp = std::env::temp_dir().join(format!("cursio-lock-copy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let repo = tmp.join("app");
    let live_copy = tmp.join("custom-wt/feat-a");
    std::fs::create_dir_all(repo.join(".git/worktrees/feat-a")).unwrap();
    std::fs::create_dir_all(&live_copy).unwrap();
    std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(live_copy.join(".git"), format!("gitdir: {}\n", repo.join(".git/worktrees/feat-a").display())).unwrap();
    std::fs::write(repo.join(".git/worktrees/feat-a/commondir"), "../..\n").unwrap();
    std::fs::write(repo.join(".git/worktrees/feat-a/HEAD"), "ref: refs/heads/feat-a\n").unwrap();
    let archived_copy = tmp.join("app-worktrees/old-task");
    let home = tmp.join("home");
    std::fs::create_dir_all(&home).unwrap();

    // The same three folders that `migrate_projects` is pinned with for the list of projects: a live copy, the project, an archived copy.
    let mut state = State { locked: vec![live_copy, repo.clone(), archived_copy], ..State::default() };
    state.migrate_projects(Some(&home));
    assert_eq!(state.locked.len(), 1, "{:?}", state.locked);
    assert!(crate::projects::same_folder(&state.locked[0], &repo), "{:?}", state.locked);
}

#[test]
fn a_lock_that_cannot_be_read_costs_the_lock_and_nothing_else() {
    // A newer build, or a hand, wrote words where folders are: the key is left out and the rest of the layout stays.
    for (name, bad) in [
        ("numbers", r#"[5, null, true]"#),
        ("an object", r#"{"app": true}"#),
        ("a word", r#""/Users/me/code/app""#),
        ("a number", "7"),
    ] {
        let text = format!(r#"{{"server_id":7,"active":0,"tabs":[],"font_size":15.0,"locked":{bad}}}"#);
        let state = load(&format!("bad-{}", name.replace(' ', "-")), &text);
        assert!(state.locked.is_empty(), "{name}: {:?}", state.locked);
        assert_eq!(state.font_size, Some(15.0), "{name}: the rest of the layout is kept");
    }
}

#[test]
fn a_lock_with_hostile_folders_is_kept_as_written_and_nothing_breaks() {
    // Not folders that exist: whatever text a person or a program wrote is a name that nothing is grouped under, and is read back whole.
    let hostile: Vec<PathBuf> = vec![
        "".into(),
        "/".into(),
        "relative/path".into(),
        "/with space/and\ttab".into(),
        "/emoji/\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}".into(),
        "/quote\"/back\\slash".into(),
        format!("/{}", "long/".repeat(2_000)).into(),
    ];
    let text = serde_json::to_string(&State { locked: hostile.clone(), ..State::default() }).unwrap();
    assert_eq!(serde_json::from_str::<State>(&text).unwrap().locked, hostile);
}
