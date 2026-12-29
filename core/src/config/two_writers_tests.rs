//! Two Cursios that read one layout file and each changed a different thing: neither change is lost (`fix150`, b451). bb lost newer toggles
//! to a window's echo of its own old copy (#6535) and a partial update wiped the settings beside it (#6465). The layout is written whole from
//! one window's memory (`State::save_to`), so the Cursio that saved last put back what the other had changed in the meantime: a second
//! Cursio on the same data folder (`session_index` says it may be there) or a trial window that was given the same home.
//!
//! A process has a memory of its own of what the file was, and a test is one process: each Cursio here has its own (`Cursio`), as two
//! processes have. A key that both changed is the one that saves last, as it was and as it stays.

use super::*;
use crate::atomic_file::kit;

/// A Cursio of its own: what it knows of the layout file is kept here and not shared with another.
#[derive(Default)]
struct Cursio {
    synced: Synced,
}

impl Cursio {
    /// Reads the file as a window comes up, and ends the restore with a first save (the mark that it is going on is gone from the file).
    fn comes_up(&self, path: &std::path::Path) -> State {
        let state = State::load_from_in(path, &self.synced);
        self.saves(&state, path);
        state
    }

    fn saves(&self, state: &State, path: &std::path::Path) {
        state.save_to_in(path, &mut |file, bytes| std::io::Write::write_all(file, bytes), &self.synced).unwrap();
    }
}

fn tab(name: &str, pane: u32) -> TabState {
    TabState {
        root: NodeState::Leaf { pane, cwd: None },
        focused: pane,
        name: Some(name.to_string()),
        kept_with: None,
        pinned: false,
        marks: Default::default(),
        zoomed: None,
        managers: Vec::new(),
        agents: Default::default(),
        floats: Vec::new(),
        panel: None,
    }
}

/// A file of its own with the layout `state` in it, and the Cursio that wrote it.
fn file_with(name: &str, state: State) -> (PathBuf, PathBuf) {
    let dir = kit::folder(name);
    let path = dir.join("state.json");
    state.save_to(&path).unwrap();
    (dir, path)
}

#[test]
fn two_configs_loaded_from_one_file_both_toggle_and_save_and_neither_toggle_is_lost() {
    let (dir, path) = file_with("two-writers-toggle", State { server_id: 5, ..State::default() });
    let (first, second) = (Cursio::default(), Cursio::default());
    let (mut one, mut other) = (first.comes_up(&path), second.comes_up(&path));
    one.files = true;
    first.saves(&one, &path);
    // The second never read what the first just did.
    other.sessions = true;
    second.saves(&other, &path);
    let now = State::load_from(&path);
    assert!(now.files, "the panel that the first window opened is open still: {now:?}");
    assert!(now.sessions, "the panel that the second window opened is open: {now:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_one_cursio_never_changed_follows_the_file_for_as_long_as_it_runs() {
    let (dir, path) = file_with("two-writers-follow", State { server_id: 5, ..State::default() });
    let (first, second) = (Cursio::default(), Cursio::default());
    let (mut one, other) = (first.comes_up(&path), second.comes_up(&path));
    let mut other = State { sidebar_width: Some(300.0), ..other };
    second.saves(&other, &path);
    // The first changes something else, twice; the width that the second took stays in the file, and is not undone by the third save.
    for files in [true, false, true] {
        one.files = files;
        first.saves(&one, &path);
        assert_eq!(State::load_from(&path).sidebar_width, Some(300.0), "the width of the other is kept at a save with files {files}");
    }
    // The second goes on, with the toggle of the first still unknown to it.
    other.usage_month = true;
    second.saves(&other, &path);
    let now = State::load_from(&path);
    assert_eq!((now.files, now.usage_month, now.sidebar_width), (true, true, Some(300.0)), "{now:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_key_that_both_changed_is_the_one_of_the_cursio_that_saves_last() {
    let (dir, path) = file_with("two-writers-same-key", State { server_id: 5, ..State::default() });
    let (first, second) = (Cursio::default(), Cursio::default());
    let (mut one, mut other) = (first.comes_up(&path), second.comes_up(&path));
    one.sidebar_width = Some(250.0);
    other.sidebar_width = Some(310.0);
    first.saves(&one, &path);
    second.saves(&other, &path);
    assert_eq!(State::load_from(&path).sidebar_width, Some(310.0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_tabs_and_what_stands_with_them_are_written_together_or_left_as_the_file_has_them() {
    let (dir, path) = file_with("two-writers-tabs", State { server_id: 5, tabs: vec![tab("one", 1)], ..State::default() });
    let (first, second) = (Cursio::default(), Cursio::default());
    let (mut one, mut other) = (first.comes_up(&path), second.comes_up(&path));
    // The first opens a tab and goes to it; the second only opens a panel: the tabs and the place in them are the first's.
    one.tabs.push(tab("two", 2));
    one.active = 1;
    first.saves(&one, &path);
    other.files = true;
    second.saves(&other, &path);
    let now = State::load_from(&path);
    assert_eq!((now.tabs.len(), now.active, now.files), (2, 1, true), "{now:?}");
    // The second then closes its only tab: all of the layout is the second's now, and `active` is a place in the tabs that it wrote.
    other.tabs.clear();
    other.active = 0;
    second.saves(&other, &path);
    let now = State::load_from(&path);
    assert_eq!((now.tabs.len(), now.active, now.files), (0, 0, true), "{now:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_cursio_that_runs_alone_writes_what_its_memory_says_at_every_save() {
    let (dir, path) = file_with("two-writers-alone", State { server_id: 5, tabs: vec![tab("one", 1)], ..State::default() });
    let only = Cursio::default();
    let mut state = only.comes_up(&path);
    assert_eq!(State::load_from(&path), state, "a first save writes what was read");
    state.tabs.push(tab("two", 2));
    state.active = 1;
    state.files = true;
    state.projects = vec![PathBuf::from("/work/app")];
    state.window = Some(WindowState { x: 10.0, y: 20.0, width: 900.0, height: 700.0, maximized: false });
    only.saves(&state, &path);
    assert_eq!(State::load_from(&path), state);
    // Back again to what it was: a value that went back is written as it is, and so is one that is gone.
    state.files = false;
    state.projects.clear();
    state.window = None;
    only.saves(&state, &path);
    assert_eq!(State::load_from(&path), state);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_read_that_puts_the_projects_right_is_written_put_right_by_the_first_save() {
    let dir = kit::folder("two-writers-projects");
    let path = dir.join("state.json");
    std::fs::write(&path, r#"{ "server_id": 5, "projects": ["/work/app", "/work/app", "/work/docs"] }"#).unwrap();
    let only = Cursio::default();
    let state = only.comes_up(&path);
    assert_eq!(state.projects, [PathBuf::from("/work/app"), PathBuf::from("/work/docs")], "a project is told once");
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.matches("/work/app").count(), 1, "the file says it once, as it was put right: {text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_the_save_cannot_read_as_a_layout_is_written_over_with_the_memory_and_kept_beside() {
    let (dir, path) = file_with("two-writers-bad", State { server_id: 5, ..State::default() });
    let only = Cursio::default();
    let mut state = only.comes_up(&path);
    std::fs::write(&path, "this is not a layout").unwrap();
    state.files = true;
    only.saves(&state, &path);
    assert!(State::load_from(&path).files, "the memory is written when the file says nothing that can be kept");
    assert_eq!(std::fs::read_to_string(dir.join("state.json.bad")).unwrap(), "this is not a layout", "what could not be read is kept");
    // A layout that a newer build wrote is not merged into a layout of this one: the memory is written, and the file is kept as it was.
    let newer = serde_json::json!({ "version": STATE_VERSION + 1, "server_id": 9, "sessions": true }).to_string();
    std::fs::write(&path, &newer).unwrap();
    state.sidebar_width = Some(280.0);
    only.saves(&state, &path);
    let now = State::load_from(&path);
    assert_eq!((now.server_id, now.sessions, now.files, now.sidebar_width), (5, false, true, Some(280.0)), "{now:?}");
    assert_eq!(std::fs::read_to_string(dir.join("state.json.bad")).unwrap(), newer, "the newer layout is kept");
    let _ = std::fs::remove_dir_all(&dir);
}
