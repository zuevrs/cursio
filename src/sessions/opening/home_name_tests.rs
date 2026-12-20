//! What the note of a session opened in a new tab and the sheet of sessions of an agent say a folder is when it is the folder that Cursio made for an assistant that works in no Project (`folder_name_in`): the
//! name that assistant has now, as the lists of sessions and the search say it, and not the last part of the path, which is the name it had when the folder was made. Every other folder is what it was.

use super::*;
use crate::assistants::fixtures::{personal, place, store_at};
use crate::assistants::id::AssistantId;
use crate::assistants::sheet::settle_home;
use crate::assistants::store::Store;

fn with_home(store: &Store, name: &str) -> (AssistantId, std::path::PathBuf) {
    let id = store.create(personal(name)).expect("the assistant is made");
    assert_eq!(settle_home(store, &id), Ok(true), "its folder of its own is made");
    let home = store.home_of(&id, name);
    (id, home)
}

#[test]
fn a_folder_of_an_assistant_is_said_by_the_name_it_has_now_and_not_by_the_one_on_the_disk() {
    let store = store_at(&place("opening-home-name"));
    let (id, home) = with_home(&store, "Mira");
    assert_eq!(folder_name_in(&home, &store), "Mira", "as it was made");

    let seen = store.read().get(&id).expect("kept").revision;
    store.rename(&id, "Robin", seen).expect("renamed");
    assert_eq!(folder_name_in(&home, &store), "Robin", "the name now, though the folder is where it was and ends in the old one");
    assert_eq!(folder_name(&home), "Mira", "what the disk says of it is as it was");

    let seen = store.read().get(&id).expect("kept").revision;
    store.archive(&id, seen).expect("put away");
    let seen = store.read().get(&id).expect("kept").revision;
    store.let_go(&id, seen).expect("let go of");
    assert_eq!(folder_name_in(&home, &store), "Mira", "an assistant that is gone has no name to say: the folder is said as the disk says it");
}

#[test]
fn every_other_folder_is_said_as_it_was() {
    let store = store_at(&place("opening-home-others"));
    let (_, home) = with_home(&store, "Mira");
    assert_eq!(folder_name_in(Path::new("/work/app"), &store), "app");
    assert_eq!(folder_name_in(&home.join("notes"), &store), "notes", "a folder in the folder of an assistant is its own");
    let alien = std::path::PathBuf::from("/data/assistant-homes").join(format!("asst-{}", "2".repeat(32))).join("Mira");
    assert_eq!(folder_name_in(&alien, &store), "Mira", "a folder of an assistant that is not in this file");
    let thread = crate::thread_scratch::root().join("2026-11-26-1922-38f27d");
    let words = crate::thread_scratch::display_name(&thread).expect("a folder of a Thread has two words");
    assert_eq!(folder_name_in(&thread, &store), words, "and the folder of a Thread with no project keeps its two words");
}
