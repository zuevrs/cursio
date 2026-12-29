//! A folder whose name is not text, among the projects of the layout. `serde` writes no path that is not UTF-8 (half of a letter in a Windows name, a byte that no letter begins with in
//! a Unix one), so a layout that had one in `projects`, `folded`, `locked` or `strip_scope` could not be made into text at all: the window handed it over, the write failed, and the
//! tabs of the whole session were not in the file when the next start looked, with no word of it (`workspace::settings::layout_to_save` gives no layout where the text is none). The
//! folder of a pane is written in its lossy form (`workspace::settings`), and so is a folder of the projects now: after a restart it is a folder that is not there, which the window
//! says and lets go of, and every other word of the layout is as it was.

use super::*;

/// The newest layout of the fixtures: three tabs, two projects, one of them locked, and the strip shown for one project.
const NEWEST: &str = include_str!("fixtures/state_2f05185f.json");

/// A folder with a name that is no text: on Windows a surrogate that has no other half, on a Unix a byte that no letter begins with.
#[cfg(windows)]
fn odd_folder() -> PathBuf {
    use std::os::windows::ffi::OsStringExt as _;
    PathBuf::from("C:\\work").join(std::ffi::OsString::from_wide(&[0x0065, 0xD800, 0x0066]))
}

#[cfg(unix)]
fn odd_folder() -> PathBuf {
    use std::os::unix::ffi::OsStringExt as _;
    PathBuf::from("/work").join(std::ffi::OsString::from_vec(b"e\xFFf".to_vec()))
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-restore-odd-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The newest layout of the fixtures, read from a file of its own, with the folder that is no text in each of the four places that keep a folder.
fn with_the_odd_folder(dir: &std::path::Path) -> (State, PathBuf) {
    let path = dir.join("state.json");
    std::fs::write(&path, NEWEST).unwrap();
    let mut state = State::load_from(&path);
    state.projects.push(odd_folder());
    state.folded.push(odd_folder());
    state.locked.push(odd_folder());
    state.strip_scope = Some(odd_folder());
    (state, path)
}

#[test]
fn the_folder_that_these_tests_make_is_no_text_and_the_folders_of_the_fixture_are() {
    assert!(odd_folder().to_str().is_none(), "the fixture of these tests: a name that is no text");
    let state: State = serde_json::from_str(NEWEST).unwrap();
    assert!(state.projects.iter().chain(&state.locked).all(|folder| folder.to_str().is_some()));
}

#[test]
fn a_layout_with_a_folder_whose_name_is_not_text_among_its_projects_is_written_with_every_tab_it_has() {
    let dir = folder("written");
    let (state, path) = with_the_odd_folder(&dir);
    let lossy = odd_folder().to_string_lossy().into_owned();

    state.save_to(&path).expect("a folder that is no text is no reason for a layout not to be written");

    let again = State::load_from(&path);
    assert_eq!(again.tabs, state.tabs, "the tabs came back as the window had them");
    assert_eq!((again.active, again.server_id), (state.active, state.server_id));
    let said = |folders: &[PathBuf]| folders.iter().map(|folder| folder.to_string_lossy().into_owned()).collect::<Vec<_>>();
    assert_eq!(said(&again.projects), ["/Users/me/work/app", "/Users/me/work/docs", lossy.as_str()], "the project is in the list in its lossy form");
    assert_eq!(said(&again.folded), [lossy.as_str()]);
    assert_eq!(said(&again.locked), ["/Users/me/work/app", lossy.as_str()]);
    assert_eq!(again.strip_scope.as_deref().map(|folder| folder.to_string_lossy().into_owned()), Some(lossy));
    assert!(!dir.join("state.json.bad").exists(), "what was written is a layout that reads");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_text_of_a_layout_that_a_window_makes_before_it_hands_the_layout_over_is_there_for_a_folder_that_is_not_text() {
    let dir = folder("handed");
    let (state, _path) = with_the_odd_folder(&dir);
    // The window tells its layout as text first (`workspace::settings::layout_to_save`), and has no layout to save where there is none.
    let text = serde_json::to_string(&state).expect("a layout with a folder that is no text has a text");
    let read: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(read["tabs"].as_array().map(Vec::len), Some(state.tabs.len()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_folder_that_is_text_is_written_as_the_text_that_it_is() {
    let state: State = serde_json::from_str(NEWEST).unwrap();
    let written = serde_json::to_value(&state).unwrap();
    assert_eq!(written["projects"], serde_json::json!(["/Users/me/work/app", "/Users/me/work/docs"]));
    assert_eq!(written["locked"], serde_json::json!(["/Users/me/work/app"]));
    assert_eq!(written["strip_scope"], serde_json::json!("/Users/me/work/app"));
    assert!(written.get("folded").is_none(), "no folder folded: no word of it, as it always was");
    let none = serde_json::to_value(State { strip_scope: None, projects: Vec::new(), ..state }).unwrap();
    assert!(none.get("strip_scope").is_none() && none.get("projects").is_none(), "nothing to say: nothing said");
}
