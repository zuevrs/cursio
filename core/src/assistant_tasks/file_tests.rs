//! The file of the tasks: where it lies, and what is promised of reading it and writing it.

use super::Fault;
use super::file::{self, Doc, Found, VERSION};
use serde_json::json;
use std::path::{Path, PathBuf};

fn home(tag: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("assistant-tasks-file-{tag}"))
}

fn put(at: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, bytes).unwrap();
}

#[test]
fn the_file_lies_in_a_folder_of_its_own_under_the_data_folder() {
    let data = home("place");
    let at = file::place_in(&data);
    assert_eq!(at.parent().and_then(Path::parent), Some(data.as_path()));
    assert_eq!(at.file_name().and_then(|name| name.to_str()), Some("tasks.json"));
    assert_eq!(file::place(), file::place_in(&crate::config::data_dir()), "for the person, it is under Cursio's data folder");
    assert_ne!(at.parent(), crate::assistants::file::place_in(&data).parent(), "the turn on its folder is not the assistants' turn");
}

#[test]
fn a_home_that_never_handed_out_a_task_reads_as_nothing_and_reading_makes_no_file() {
    let data = home("fresh");
    let at = file::place_in(&data);
    let loaded = file::load(&at);
    assert_eq!(loaded.found, Found::Nothing);
    assert_eq!(loaded.doc, Doc::empty());
    assert!(!at.exists() && !at.parent().unwrap().exists(), "reading leaves nothing on the disk");
}

#[test]
fn what_is_saved_is_read_back_and_kept_for_the_person_alone() {
    let data = home("round");
    let at = file::place_in(&data);
    let mut doc = Doc::empty();
    doc.revision = 3;
    doc.operations.push(json!({ "title": "Check the parser" }));
    file::save(&at, &doc).unwrap();
    let loaded = file::load(&at);
    assert_eq!(loaded.found, Found::Read);
    assert_eq!(loaded.doc, doc);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&at), 0o600, "the file is the person's alone");
        assert_eq!(mode(at.parent().unwrap()) & 0o077, 0, "and so is its folder");
    }
}

#[test]
fn a_file_of_a_newer_build_is_left_as_it_is_and_nothing_may_be_written_over_it() {
    let data = home("newer");
    let at = file::place_in(&data);
    let text = format!(r#"{{"version": {}, "operations": [{{"made_by": "a newer build"}}], "added_later": 1}}"#, VERSION + 1);
    put(&at, &text);
    let loaded = file::load(&at);
    assert_eq!(loaded.found, Found::Newer(u64::from(VERSION) + 1));
    assert!(loaded.doc.operations.is_empty(), "none of it is read as ours");
    assert_eq!(loaded.found.forbids_writing(), Some(Fault::Newer(u64::from(VERSION) + 1)));
    assert_eq!(std::fs::read_to_string(&at).unwrap(), text, "the file is as the newer build left it");
    assert!(!at.with_file_name("tasks.json.bad").exists(), "a newer file is not a bad one");
}

#[test]
fn a_file_that_is_no_file_of_ours_is_kept_beside_itself_and_the_book_starts_from_nothing() {
    let cases: [(&str, &[u8]); 6] = [
        ("not json", b"{ not json"),
        ("no version", br#"{"operations": []}"#),
        ("a version in words", br#"{"version": "one", "operations": []}"#),
        ("version zero", br#"{"version": 0, "operations": []}"#),
        ("a list", b"[1, 2]"),
        ("cut in two", br#"{"version": 1, "operations": [{"title": "Che"#),
    ];
    for (tag, bytes) in cases {
        let data = home("bad");
        let at = file::place_in(&data);
        put(&at, bytes);
        let loaded = file::load(&at);
        let Found::SetAside(kept) = &loaded.found else { panic!("{tag}: {:?}", loaded.found) };
        assert_eq!(std::fs::read(kept).unwrap(), bytes, "{tag}: the copy is whole");
        assert!(!at.exists(), "{tag}: the place is free for the next write");
        assert_eq!(loaded.doc, Doc::empty(), "{tag}");
        assert_eq!(loaded.found.forbids_writing(), None, "{tag}: what was kept may be written past");
    }
}

#[test]
fn a_file_longer_than_the_most_that_is_read_is_not_read_and_is_kept() {
    let data = home("long");
    let at = file::place_in(&data);
    let text = format!(r#"{{"version": 1, "operations": [], "padding": "{}"}}"#, "x".repeat(200));
    put(&at, &text);
    let loaded = file::load_with(&at, 100);
    let Found::SetAside(kept) = &loaded.found else { panic!("{:?}", loaded.found) };
    assert_eq!(std::fs::read_to_string(kept).unwrap(), text);
    assert_eq!(file::load_with(&at, 100).found, Found::Nothing, "the place is free");
}

#[test]
fn keys_that_this_build_does_not_know_are_written_back_as_they_were() {
    let data = home("unknown");
    let at = file::place_in(&data);
    let text = json!({
        "version": VERSION,
        "revision": 7,
        "operations": [{ "title": "A", "added_later": { "deep": [1, 2, 3] } }],
        "unread": [{ "broken": true }],
        "added_later": "top",
    });
    put(&at, text.to_string());
    let loaded = file::load(&at);
    assert_eq!(loaded.found, Found::Read);
    file::save(&at, &loaded.doc).unwrap();
    let again = file::load(&at);
    assert_eq!(again.doc, loaded.doc);
    let written: serde_json::Value = serde_json::from_slice(&std::fs::read(&at).unwrap()).unwrap();
    assert_eq!(written, text, "what the file held, key for key");
}

#[test]
fn a_write_that_cannot_be_made_leaves_what_was_there_and_nothing_beside_it() {
    let data = home("blocked");
    let at = file::place_in(&data);
    // A folder where the file should be: the write says so, and no piece of it is left in the way.
    std::fs::create_dir_all(&at).unwrap();
    let fault = file::save(&at, &Doc::empty()).unwrap_err();
    assert!(matches!(fault, Fault::Disk(_)), "{fault:?}");
    assert!(at.is_dir());
    assert_eq!(std::fs::read_dir(at.parent().unwrap()).unwrap().count(), 1);
}

#[test]
fn a_write_past_the_most_is_refused_and_the_file_stays() {
    let data = home("past");
    let at = file::place_in(&data);
    let mut doc = Doc::empty();
    doc.operations.push(json!({ "title": "A" }));
    file::save(&at, &doc).unwrap();
    let before = std::fs::read(&at).unwrap();
    doc.operations.push(json!({ "title": "x".repeat(500) }));
    assert_eq!(file::save_with(&at, &doc, 200), Err(Fault::TooBig));
    assert_eq!(std::fs::read(&at).unwrap(), before);
}

#[test]
fn the_words_of_a_fault_say_what_to_do_and_name_no_file_of_the_person() {
    for fault in [Fault::Newer(9), Fault::TooBig, Fault::Disk("the disk is full".into()), Fault::Unreadable("permission was denied".into())] {
        let words = fault.to_string();
        assert!(!words.is_empty() && !words.contains('/') && !words.contains('\\'), "{words}");
    }
}
