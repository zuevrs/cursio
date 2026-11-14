//! What was left to mend in the reading and the saving of the layout file after the old state came back: the keys of a newer layout (b1621),
//! a list that one bad entry spoiled whole (b1622), a Computer that the settings no longer have (b1623), the folders that the start of a
//! window asks about (b1624), and a file that another program holds or that an editor saved with a mark in front of it (b1625). The thread
//! that writes the layout (b1626) has its own file, `layout_writer_tests`.

use super::*;
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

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

// ---- b1625: a file that another program holds ----

#[test]
fn a_read_that_is_refused_for_a_moment_is_asked_again_until_it_is_answered_or_the_patience_is_gone() {
    let (patience, step) = (Duration::from_secs(5), Duration::from_millis(1));
    let mut asked = 0;
    let answer = again_while_held(
        || {
            asked += 1;
            if asked < 3 { Err(std::io::Error::other("held")) } else { Ok(asked) }
        },
        |_| true,
        patience,
        step,
    );
    assert_eq!(answer.unwrap(), 3, "two refusals and then the answer");
    // A file that stays held: the last refusal is the answer, after more than one ask and not after a long time.
    let mut asked = 0;
    let began = Instant::now();
    let answer: std::io::Result<()> = again_while_held(
        || {
            asked += 1;
            Err(std::io::Error::other("held"))
        },
        |_| true,
        Duration::from_millis(60),
        Duration::from_millis(5),
    );
    assert!(answer.is_err() && asked > 1 && began.elapsed() < crate::testkit::slack_for(Duration::from_secs(5)), "asked {asked} times, for {:?}", began.elapsed());
    // A refusal that no moment mends is the answer at once.
    let mut asked = 0;
    let answer: std::io::Result<()> = again_while_held(
        || {
            asked += 1;
            Err(std::io::Error::from(std::io::ErrorKind::NotFound))
        },
        held_for_a_moment,
        patience,
        step,
    );
    assert_eq!((answer.unwrap_err().kind(), asked), (std::io::ErrorKind::NotFound, 1));
}

#[test]
fn what_a_moment_mends_is_what_a_windows_holds_and_a_unix_has_nothing_of_it() {
    for code in [32, 33] {
        assert_eq!(held_for_a_moment(&std::io::Error::from_raw_os_error(code)), cfg!(windows), "os error {code}");
    }
    assert_eq!(held_for_a_moment(&std::io::Error::from(std::io::ErrorKind::PermissionDenied)), cfg!(windows));
    assert!(!held_for_a_moment(&std::io::Error::from(std::io::ErrorKind::NotFound)));
    assert!(!held_for_a_moment(&std::io::Error::other("the disk is full")));
}

/// A Windows editor saves a file with a mark in front of the text and the line ends of that system.
fn as_an_editor_of_windows_saves(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(text.replace('\n', "\r\n").as_bytes());
    bytes
}

/// A program that opened the file and lets no other have it, for as long as the handle lives: a scan, a program that writes in place.
#[cfg(windows)]
fn hold(path: &Path) -> std::fs::File {
    let mut options = std::fs::OpenOptions::new();
    std::os::windows::fs::OpenOptionsExt::share_mode(options.read(true), 0);
    options.open(path).unwrap()
}

#[cfg(windows)]
#[test]
fn a_layout_that_another_program_holds_at_the_start_is_read_when_it_lets_go() {
    // The holder lets go after a while that a loaded machine does not keep to (its thread was once late by half a second): the read waits for
    // it as long as it takes. That the wait has an end is the next test's, and the one of `again_while_held`.
    PATIENCE_OF_THIS_THREAD.with(|patience| patience.set(Some(Duration::from_secs(60))));
    let path = put("held-at-start", layout().to_string().as_bytes());
    let held = hold(&path);
    let lets_go = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        drop(held);
    });
    let began = Instant::now();
    let state = State::load_from(&path);
    lets_go.join().unwrap();
    assert_eq!(state.tabs.len(), 3, "the window began empty, {:?} after it began to read", began.elapsed());
    assert!(!bad_of(&path).exists(), "a layout that was held for a moment was kept as one that cannot be read");
    done(&path);
}

#[cfg(windows)]
#[test]
fn a_layout_that_stays_held_is_what_this_process_knew_of_it_and_the_file_is_left_as_it_is() {
    let path = put("held-for-good", layout().to_string().as_bytes());
    let first = State::load_from(&path);
    assert_eq!(first.tabs.len(), 3);
    let before = std::fs::read(&path).unwrap();
    let held = hold(&path);
    let again = State::load_from(&path);
    drop(held);
    assert_eq!(again, first, "the window was not given what was read before");
    assert_eq!(std::fs::read(&path).unwrap(), before, "the file was written while it was held");
    assert!(!bad_of(&path).exists());
    done(&path);
}

// ---- b1625: ONE reader for the start and for a running window ----

#[cfg(windows)]
#[test]
fn a_layout_that_an_editor_saved_with_a_mark_while_the_window_ran_is_merged_and_not_set_aside() {
    let path = put("mark-while-running", layout().to_string().as_bytes());
    let started = State::load_from(&path);
    started.save_to(&path).unwrap();
    // The person changes the font size in an editor of Windows and saves: the mark is in front of the text.
    let mut edited = read(&path);
    edited["font_size"] = json!(17.0);
    std::fs::write(&path, as_an_editor_of_windows_saves(&serde_json::to_string_pretty(&edited).unwrap())).unwrap();
    // The window changes what the person did not touch, and saves.
    let mut window = started.clone();
    window.active = 2;
    window.save_to(&path).unwrap();
    let written = read(&path);
    assert_eq!(written["font_size"], 17.0, "what the person wrote was written over");
    assert_eq!(written["active"], 2);
    assert!(!bad_of(&path).exists(), "the file was kept as one that cannot be read");
    done(&path);
}

#[test]
fn the_wake_map_keeps_the_tabs_of_a_file_that_the_start_reads_in_the_same_way() {
    let bytes = as_an_editor_of_windows_saves(&layout().to_string());
    // What the start makes of the file (a Windows takes the mark off, a Unix sets the file aside), and what the wake map must leave of it.
    let probe = put("mark-start", &bytes);
    let at_the_start = State::load_from(&probe).tabs.len();
    done(&probe);
    let path = put("mark-wake", &bytes);
    State::remember_wake_in(&path, "mini", info());
    assert_eq!(State::load_from(&path).tabs.len(), at_the_start, "the tabs are not what the start reads of the file");
    assert_eq!(at_the_start, if cfg!(windows) { 3 } else { 0 });
    done(&path);
}

// ---- b1624: the folders that the start of a window asks about ----

#[test]
fn the_folders_of_a_tab_are_those_of_its_panes_in_order_and_then_the_floating_ones() {
    let tab: TabState = serde_json::from_value(json!({
        "root": { "split": { "axis": "columns", "ratio": 0.5,
            "first": { "leaf": { "pane": 1, "cwd": "/work/one" } },
            "second": { "split": { "axis": "rows", "ratio": 0.5,
                "first": { "leaf": { "pane": 2 } },
                "second": { "leaf": { "pane": 3, "cwd": "/work/three" } } } } } },
        "focused": 1,
        "floats": [{ "pane": 4, "cwd": "/work/float" }, { "pane": 5 }],
    }))
    .unwrap();
    assert_eq!(tab.folders(), ["/work/one", "/work/three", "/work/float"]);
    let bare: TabState = serde_json::from_value(json!({ "root": { "leaf": { "pane": 1 } }, "focused": 1 })).unwrap();
    assert!(bare.folders().is_empty());
}

// ---- b1623: a Computer that the layout had open and the settings no longer have ----

#[test]
fn a_computer_that_the_settings_no_longer_have_is_named_and_said_to_be_gone_from_them() {
    let one = computers_gone_words(&["devbox"]).unwrap();
    assert_eq!(one, r#"The Computer "devbox" is no longer in your settings, so it was not opened"#);
    let two = computers_gone_words(&["devbox", "dev lab"]).unwrap();
    assert_eq!(two, r#"The Computers "devbox" and "dev lab" are no longer in your settings, so they were not opened"#);
    let three = computers_gone_words(&["a", "b", "c"]).unwrap();
    assert_eq!(three, r#"The Computers "a", "b" and "c" are no longer in your settings, so they were not opened"#);
    for words in [&one, &two, &three] {
        assert!(words.contains("no longer in your settings"), "{words}");
        assert!(!words.contains('\n'), "a note is one line: {words:?}");
    }
}

#[test]
fn the_names_of_many_computers_are_three_and_a_count_and_a_name_is_said_once() {
    let many = computers_gone_words(&["a", "b", "c", "d", "e", "f"]).unwrap();
    assert_eq!(many, r#"The Computers "a", "b", "c" and 3 more are no longer in your settings, so they were not opened"#);
    // A name that the layout has twice is one Computer, and a blank one is none.
    let again = computers_gone_words(&["devbox", " devbox ", "", "  "]).unwrap();
    assert_eq!(again, computers_gone_words(&["devbox"]).unwrap());
    assert_eq!(computers_gone_words(&[]), None);
    assert_eq!(computers_gone_words(&["", "   "]), None);
}
