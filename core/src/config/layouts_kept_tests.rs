//! The named layouts of a project in the layout file (`State::layouts`, `named_layouts.rs`): what was written comes back, a layout that cannot be read is left out and the rest of the file is kept,
//! a file from before has none, and a save from a window that changed none leaves the layouts that another Cursio wrote.

use super::*;
use crate::atomic_file::kit;
use crate::named_layouts::{Layout, Slot};
use serde_json::{Value, json};

/// `text` as the layout file of a folder of its own, loaded the way the window loads it: what came back, and the folder.
fn load(name: &str, text: &str) -> (State, PathBuf) {
    let dir = kit::folder(name);
    std::fs::write(dir.join("state.json"), text).unwrap();
    (State::load_from(&dir.join("state.json")), dir)
}

/// A layout of one tab with one pane.
fn layout(name: &str, project: &str) -> Layout {
    Layout { name: name.to_string(), project: project.to_string(), tabs: vec![Slot { root: NodeState::Leaf { pane: 1, cwd: None }, focused: 1, ..Slot::default() }], ..Layout::default() }
}

/// The file of a window with one tab and the layouts `kept`, as a JSON value that a test may damage.
fn file_with(kept: &[Layout]) -> Value {
    let mut file = serde_json::to_value(State::default()).expect("a layout is written");
    file["tabs"] = json!([{"root": {"leaf": {"pane": 1, "cwd": null}}, "focused": 1, "name": "work"}]);
    if !kept.is_empty() {
        file["layouts"] = serde_json::to_value(kept).expect("layouts are written");
    }
    file
}

#[test]
fn layouts_that_were_written_come_back_with_the_tabs_and_in_the_order_they_were_made() {
    let kept = [layout("review", "/p/app"), layout("focus", "/p/app"), layout("other", "/p/web")];
    let (state, dir) = load("layouts-roundtrip", &file_with(&kept).to_string());
    assert_eq!(state.layouts, kept, "the layouts are as they were written");
    assert_eq!(state.tabs.len(), 1, "and the tabs are there");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_layout_that_cannot_be_read_is_left_out_and_the_others_and_the_tabs_are_kept() {
    let kept = [layout("review", "/p/app"), layout("focus", "/p/app")];
    let mut file = file_with(&kept);
    let good = file["layouts"].as_array().cloned().expect("the layouts are a list");
    // A layout of a newer kind, one that is not an object, and one whose tabs are not tabs, between the two that read.
    file["layouts"] = json!([good[0], {"name": ["not", "a", "name"], "tabs": 5}, "text", {"name": "broken", "tabs": [{"root": 7}]}, good[1]]);
    let (state, dir) = load("layouts-damaged", &file.to_string());
    assert_eq!(state.layouts, kept, "the layouts that read are kept, in their order");
    assert_eq!(state.tabs.len(), 1, "the tabs of the window are kept");
    assert!(dir.join("state.json").exists(), "and the file was not set aside for one layout that did not read");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_from_before_has_no_layouts_and_a_window_with_none_writes_no_key() {
    let mut file = file_with(&[]);
    assert!(file.get("layouts").is_none(), "a window with no layout writes no key: the file is the one it always was");
    file.as_object_mut().expect("the file is an object").remove("layouts");
    let (state, dir) = load("layouts-before", &file.to_string());
    assert!(state.layouts.is_empty(), "a file from before has none");
    assert_eq!(state.tabs.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_save_that_changed_no_layout_leaves_the_layouts_another_cursio_wrote_and_one_that_changed_them_wins() {
    let known = file_with(&[layout("review", "/p/app")]);
    let theirs = file_with(&[layout("review", "/p/app"), layout("theirs", "/p/app")]);
    // This window changed only the tabs: the file keeps the layouts that it has now.
    let mut ours = known.clone();
    ours["active"] = json!(1);
    let merged = merged_layout(&known, &ours, &theirs).expect("three layouts of a window");
    assert_eq!(merged["layouts"], theirs["layouts"], "the layouts of the other are not put back to what this window knew");
    // This window changed the layouts: what it says is what is written.
    let mut ours = known.clone();
    ours["layouts"] = json!([]);
    let merged = merged_layout(&known, &ours, &theirs).expect("three layouts of a window");
    assert_eq!(merged.get("layouts"), ours.get("layouts"), "a window that took its layouts away says so");
}
