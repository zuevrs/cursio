//! The file of the folders: where it lies, and what is promised of reading it and writing it.

use super::*;
use serde_json::json;

fn data(tag: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("project-folders-file-{tag}"))
}

fn put(at: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, bytes).unwrap();
}

#[test]
fn the_file_lies_in_a_folder_of_its_own_under_the_data_folder() {
    let data = data("place");
    let at = place_in(&data);
    assert_eq!(at.parent().and_then(Path::parent), Some(data.as_path()));
    assert_eq!(at.file_name().and_then(|name| name.to_str()), Some("project_folders.json"));
    assert_eq!(place(), place_in(&crate::config::data_dir()), "for the person, it is under Cursio's data folder");
}

#[test]
fn a_home_that_never_kept_a_folder_reads_as_nothing_and_reading_makes_no_file() {
    let data = data("fresh");
    let at = place_in(&data);
    let loaded = load(&at);
    assert_eq!(loaded.found, Found::Nothing);
    assert_eq!(loaded.doc, Doc::empty());
    assert!(!at.exists() && !at.parent().unwrap().exists(), "reading leaves nothing on the disk, so a Project with no folder costs no file");
}

#[test]
fn what_is_saved_is_read_back_and_kept_for_the_person_alone() {
    let data = data("round");
    let at = place_in(&data);
    let mut doc = Doc::empty();
    doc.revision = 3;
    doc.projects.push(json!({ "root": "/work/app", "folders": [] }));
    save(&at, &doc).unwrap();
    let loaded = load(&at);
    assert_eq!(loaded.found, Found::Read);
    assert_eq!(loaded.doc, doc);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&at), 0o600, "the file is the person's alone");
        assert_eq!(mode(at.parent().unwrap()) & 0o077, 0, "and so is its folder");
    }
    let beside: Vec<_> = std::fs::read_dir(at.parent().unwrap()).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(beside.len(), 1, "a write leaves no staging file beside the file: {beside:?}");
}

#[test]
fn a_file_of_a_newer_build_is_left_as_it_is_and_nothing_may_be_written_over_it() {
    let data = data("newer");
    let at = place_in(&data);
    let newer = json!({ "version": VERSION + 1, "projects": [{ "root": "/work/app", "somethingNew": true }] }).to_string();
    put(&at, &newer);
    let loaded = load(&at);
    assert_eq!(loaded.found, Found::Newer(u64::from(VERSION) + 1));
    assert!(loaded.doc.projects.is_empty(), "nothing of it is read");
    assert_eq!(loaded.found.forbids_writing(), Some(Fault::Newer(u64::from(VERSION) + 1)));
    assert_eq!(std::fs::read_to_string(&at).unwrap(), newer, "the file is exactly as the newer build wrote it");
}

#[test]
fn a_file_that_is_no_file_of_ours_is_kept_beside_itself_and_the_store_starts_from_nothing() {
    let data = data("bad");
    let at = place_in(&data);
    for (name, bytes) in [("not json", "this is not json".to_string()), ("no version", json!({ "projects": [] }).to_string()), ("version zero", json!({ "version": 0 }).to_string())] {
        put(&at, &bytes);
        let loaded = load(&at);
        let Found::SetAside(kept) = &loaded.found else { panic!("{name}: {:?}", loaded.found) };
        assert_eq!(std::fs::read_to_string(kept).unwrap(), bytes, "{name}: what was in the file is kept whole");
        assert!(!at.exists(), "{name}: and the place is free for the next write");
        assert_eq!(loaded.found.forbids_writing(), None, "{name}");
    }
}

#[test]
fn a_file_that_is_longer_than_is_ever_written_is_kept_aside_and_one_is_never_written_past_it() {
    let data = data("big");
    let at = place_in(&data);
    let mut doc = Doc::empty();
    doc.projects.push(json!({ "root": "/work/app", "folders": [], "note": "x".repeat(200) }));
    assert_eq!(save_with(&at, &doc, 100), Err(Fault::TooBig));
    assert!(!at.exists(), "a write that is too big writes nothing");
    save_with(&at, &doc, 10_000).unwrap();
    assert!(matches!(load_with(&at, 100).found, Found::SetAside(_)), "a file that is longer than is read is not one that this code wrote");
}

#[test]
fn a_key_that_this_build_does_not_know_is_written_back_as_it_was() {
    let data = data("unknown");
    let at = place_in(&data);
    put(&at, json!({ "version": 1, "revision": 4, "projects": [], "future": { "a": [1, 2] } }).to_string());
    let loaded = load(&at);
    assert_eq!(loaded.found, Found::Read);
    save(&at, &loaded.doc).unwrap();
    let again: serde_json::Value = serde_json::from_slice(&std::fs::read(&at).unwrap()).unwrap();
    assert_eq!(again["future"], json!({ "a": [1, 2] }), "a build that is older than the file does not undo what a newer one added");
    assert_eq!(again["revision"], 4);
}
