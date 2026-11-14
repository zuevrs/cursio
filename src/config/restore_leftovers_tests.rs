//! What the second pass of `night_restore_old_state` left in the reading and the saving of the layout file: the keys of a newer layout
//! (b1621), a list that one bad entry spoiled whole (b1622), and a file that another program holds or that an editor saved with a mark in
//! front of it (b1625).

use super::*;
use serde_json::{Value, json};
use std::path::Path;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-leftovers-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `bytes` as the layout file of a folder of its own.
fn put(name: &str, bytes: &[u8]) -> PathBuf {
    let path = folder(name).join("state.json");
    std::fs::write(&path, bytes).unwrap();
    path
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn done(path: &Path) {
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

fn bad_of(path: &Path) -> PathBuf {
    path.with_file_name("state.json.bad")
}

fn tab(pane: u32) -> Value {
    json!({ "root": { "leaf": { "pane": pane, "cwd": "/Users/me/work/app" } }, "focused": pane })
}

/// Three tabs, the second in front: all that a window of this build says of itself, and no more.
fn layout() -> Value {
    json!({ "server_id": 1_761_900_000u64, "active": 1, "tabs": [tab(1), tab(2), tab(3)] })
}

fn info() -> crate::wake::WakeInfo {
    crate::wake::WakeInfo { mac: "aa:bb:cc:dd:ee:ff".into(), broadcast: "10.0.0.255".into() }
}

// ---- b1621: the keys of a newer layout ----

/// What a build that is newer than this one wrote into the layout and this one has no field for.
fn future_keys() -> Value {
    json!({
        "tab_groups": [{ "name": "work", "tabs": [1, 2], "colour": null }],
        "glass_tint": { "red": 0.25, "steps": [1, 2, 3] },
        "zz_last": "kept",
    })
}

#[test]
fn the_keys_of_a_newer_layout_are_in_the_file_after_a_load_and_after_every_save() {
    let future = future_keys();
    let mut text = layout();
    text.as_object_mut().unwrap().extend(future.as_object().unwrap().clone());
    let path = put("future-keys", text.to_string().as_bytes());
    let started = State::load_from(&path);
    assert_eq!(started.tabs.len(), 3);
    let in_the_file = |when: &str| {
        let written = read(&path);
        for (key, value) in future.as_object().unwrap() {
            assert_eq!(written.get(key), Some(value), "{when}: `{key}` is not in the file as it was");
        }
    };
    // The load writes the layout again at once, with the mark of a restore: what it writes has them.
    in_the_file("after the load");
    // A window keeps its own memory, which has no word of keys that its build has no field for: its save is that memory.
    let mut window: State = serde_json::from_value(layout()).unwrap();
    window.save_to(&path).unwrap();
    in_the_file("after a save");
    window.active = 2;
    window.save_to(&path).unwrap();
    in_the_file("after a save that changed the layout");
    assert_eq!(read(&path)["active"], 2);
    assert!(!bad_of(&path).exists(), "the file was kept as one that cannot be read");
    assert_eq!(State::load_from(&path).tabs.len(), 3);
    done(&path);
}

#[test]
fn a_key_that_a_newer_build_wrote_while_this_one_ran_is_not_put_back_by_its_save() {
    // Two Cursios on one file (`merged_layout`): the other one is the newer, and it writes a key after this one has read the file.
    let path = put("future-while-running", layout().to_string().as_bytes());
    let started = State::load_from(&path);
    let mut other = read(&path);
    other["tab_groups"] = json!([{ "name": "work" }]);
    std::fs::write(&path, other.to_string()).unwrap();
    let mut window = started.clone();
    window.font_size = Some(15.0);
    window.save_to(&path).unwrap();
    let written = read(&path);
    assert_eq!(written["tab_groups"], json!([{ "name": "work" }]), "the key of the other was taken away");
    assert_eq!(written["font_size"], 15.0);
    done(&path);
}

#[test]
fn the_wake_map_is_not_taken_for_a_key_of_a_newer_layout() {
    let mut text = layout();
    text["zz_last"] = json!("kept");
    text["wake"] = json!({ "mini": { "mac": "00:00:00:00:00:01", "broadcast": "192.168.1.255" } });
    let path = put("future-wake-map", text.to_string().as_bytes());
    let state = State::load_from(&path);
    state.save_to(&path).unwrap();
    State::remember_wake_in(&path, "mini", info());
    let written = read(&path);
    assert_eq!(written["zz_last"], "kept");
    assert_eq!(written["wake"]["mini"]["mac"], "aa:bb:cc:dd:ee:ff", "the map that was written last is not what the file holds");
    assert_eq!(written["wake"].as_object().unwrap().len(), 1);
    done(&path);
}


// ---- b1622: one bad entry among good ones ----

#[test]
fn one_spoiled_entry_costs_that_entry_and_not_its_list() {
    let closed = |title: &str| json!({ "title": title, "cwd": "/Users/me/work/app" });
    let wait = |thread: &str| json!({ "thread": thread, "name": "Fix the build", "resets_at": 1_761_999_999 });
    let mut text = layout();
    // A number, a word, nothing and a record of the wrong shape: each is one entry that cannot be read.
    text["closed_tabs"] = json!([closed("one"), 7, null, { "title": 5 }, closed("two")]);
    text["limit_waits"] = json!([wait("a"), { "thread": 7 }, wait("b")]);
    text["muted"] = json!([1, "three", -1, 3]);
    let original = text.to_string();
    let path = put("spoiled-entry", original.as_bytes());
    let state = State::load_from(&path);
    assert_eq!(state.tabs.len(), 3, "the tabs are not what a list says");
    let titles: Vec<&str> = state.closed_tabs.iter().map(|closed| closed.title.as_str()).collect();
    assert_eq!(titles, ["one", "two"], "the good closed tabs");
    let threads: Vec<&str> = state.limit_waits.iter().map(|wait| wait.thread.as_str()).collect();
    assert_eq!(threads, ["a", "b"], "the good waits");
    assert_eq!(state.muted, [1, 3], "the good numbers");
    // What was left out is beside the layout, as it was; and the layout that is written next is read again as it is.
    assert_eq!(std::fs::read_to_string(bad_of(&path)).unwrap_or_default(), original, "the file as it was is not kept");
    state.save_to(&path).unwrap();
    assert_eq!(State::load_from(&path), state, "the next save changed what was read");
    done(&path);
}

#[test]
fn a_list_with_no_entry_that_can_be_read_is_empty_and_the_rest_stays() {
    let mut text = layout();
    text["closed_tabs"] = json!([{ "title": 5 }, "x", 7, null]);
    text["limit_waits"] = json!(["a", 1]);
    text["muted"] = json!(["three"]);
    let path = put("spoiled-all", text.to_string().as_bytes());
    let state = State::load_from(&path);
    assert_eq!((state.tabs.len(), state.closed_tabs.len(), state.limit_waits.len(), state.muted.len()), (3, 0, 0, 0));
    assert_eq!(state.active, 1);
    done(&path);
}

