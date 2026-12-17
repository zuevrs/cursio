//! The file of the yes's: what is read, what is kept as it was found, and what is never written over.

use super::book::Book;
use super::file::{Doc, VERSION, forbids_writing, load, place, place_in, save_with};
use super::ledger::Grants;
use super::refusal::Refused;
use crate::assistant_tasks::file::Found;
use serde_json::{Value, json};
use std::path::PathBuf;

fn file_for(tag: &str) -> PathBuf {
    place_in(&crate::testkit::scratch::fresh(&format!("assistant-grants-file-{tag}")))
}

fn put(file: &PathBuf, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn note(grants: &Grants) -> Result<(), Refused> {
    grants.change(|book, now| {
        book.note_refusal(None, None, &Refused::NoGrant, now);
        Ok(())
    })
}

#[test]
fn a_file_that_is_not_there_is_nothing() {
    let loaded = load(&file_for("absent"));
    assert_eq!(loaded.found, Found::Nothing);
    assert!(loaded.doc.grants.is_empty() && loaded.doc.rules.is_empty() && loaded.doc.log.is_empty());
}

#[test]
fn what_is_written_is_read_back_and_a_key_of_a_later_build_survives() {
    let file = file_for("round");
    put(&file, &json!({"version": 1, "revision": 4, "grants": [], "rules": [], "log": [], "from_later": {"kept": true}}).to_string());
    let grants = Grants::at(file.clone());
    note(&grants).unwrap();
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(written["from_later"], json!({"kept": true}), "a key that this build does not know is written back as it was");
    assert_eq!(written["revision"], json!(5), "every write goes one up");
    assert_eq!(written["log"].as_array().unwrap().len(), 1);
    assert_eq!(grants.read().log().len(), 1);
}

#[test]
fn a_file_of_a_newer_build_is_left_exactly_as_it_is() {
    let file = file_for("newer");
    let text = json!({"version": VERSION + 40, "grants": ["whatever a later build keeps"]}).to_string();
    put(&file, &text);
    assert_eq!(load(&file).found, Found::Newer(u64::from(VERSION) + 40));
    assert_eq!(forbids_writing(&load(&file).found), Some(Refused::Newer(u64::from(VERSION) + 40)));
    assert_eq!(note(&Grants::at(file.clone())), Err(Refused::Newer(u64::from(VERSION) + 40)));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "nothing was written over it");
}

#[test]
fn a_file_that_is_no_file_of_ours_is_kept_beside_itself() {
    let file = file_for("not-ours");
    put(&file, "this is not json at all");
    let loaded = load(&file);
    let Found::SetAside(kept) = &loaded.found else { panic!("kept beside itself, not {:?}", loaded.found) };
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "this is not json at all");
    assert!(!file.exists(), "the book starts from nothing");
    let grants = Grants::at(file.clone());
    note(&grants).unwrap();
    assert!(file.exists(), "and can be written then");
}

#[test]
fn a_file_that_would_be_too_big_is_not_written() {
    let file = file_for("big");
    assert_eq!(save_with(&file, &Doc::empty(), 10), Err(Refused::TooBig));
    assert!(!file.exists());
}

#[test]
fn a_row_that_cannot_be_read_is_kept_and_written_back() {
    let file = file_for("unread");
    put(&file, &json!({"version": 1, "grants": [{"nonsense": true}], "rules": [], "log": [{"also": "nonsense"}]}).to_string());
    let book = Book::from_loaded(load(&file));
    assert!(book.grants().is_empty() && book.log().is_empty());
    assert_eq!(book.unread().len(), 2);
    note(&Grants::at(file.clone())).unwrap();
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(written["unread"].as_array().unwrap().len(), 2, "what nothing could be made of is not lost with the rest");
}

#[test]
fn the_file_of_a_person_lies_in_a_folder_of_its_own_and_is_not_the_file_of_the_tasks() {
    let data = crate::config::data_dir();
    let place = place();
    assert_eq!(place.parent().and_then(|folder| folder.parent()), Some(data.as_path()), "the turn to change it is on a folder that holds nothing else");
    assert_ne!(place.parent(), crate::assistant_tasks::file::place().parent());
    // Only the handle is made: nothing is read from, or written to, the person's own folder here.
    let _ = Grants::here();
}
