//! What a folder of its own is called once its assistant has another name (`Snapshot::home_name`). The folder is made with the name the assistant had then and a rename leaves it where it is (the agents keep
//! their sessions by its place), so the last part of its path says the old name, and two folders can end in one name. The id in the path says whose folder it is (`owner_of_home`) and the file says what
//! that assistant is called now. Real folders in a scratch place; nothing is started.

use super::fixtures::{empty, personal, place, store_at};
use super::id::AssistantId;
use super::sheet::settle_home;
use super::store::{Store, owner_of_home};
use std::path::{Path, PathBuf};

/// A personal assistant called `name` that has its folder of its own, made on the disk, and the folder.
fn with_home(store: &Store, name: &str) -> (AssistantId, PathBuf) {
    let id = store.create(personal(name)).expect("the assistant is made");
    assert_eq!(settle_home(store, &id), Ok(true), "its folder of its own is made");
    let home = store.home_of(&id, name);
    assert!(home.is_dir(), "the folder is on the disk: {home:?}");
    (id, home)
}

/// The revision of the assistant now, which the next change is made from.
fn seen(store: &Store, id: &AssistantId) -> u64 {
    store.read().get(id).expect("the assistant is kept").revision
}

/// What the file says that the folder `home` is called now.
fn named(store: &Store, home: &Path) -> Option<String> {
    store.read().home_name(home).map(str::to_string)
}

fn last_part(path: &Path) -> Option<&str> {
    path.file_name().and_then(|part| part.to_str())
}

#[test]
fn a_folder_of_its_own_is_called_by_the_name_its_assistant_has_now_and_not_by_the_one_it_was_made_with() {
    let store = store_at(&place("home-name-renamed"));
    let (id, home) = with_home(&store, "Mira");
    assert_eq!(named(&store, &home).as_deref(), Some("Mira"), "as it was made");

    store.rename(&id, "Robin", seen(&store, &id)).expect("renamed");
    assert_eq!(named(&store, &home).as_deref(), Some("Robin"), "the same folder, called by the new name");
    assert_eq!(last_part(&home), Some("Mira"), "the disk still says the name it was made with: nothing was moved");
    assert!(home.is_dir(), "and the folder is where it was");
}

#[test]
fn two_folders_that_end_in_one_name_are_each_called_by_their_own_assistant() {
    let store = store_at(&place("home-name-alike"));
    let (first, old) = with_home(&store, "Mira");
    store.rename(&first, "Ada", seen(&store, &first)).expect("renamed");
    // The name that it left is kept for it until it lets go of it: only then can another assistant be called that.
    store.release_former_name(&first, "Mira").expect("the old name is let go of");
    let (second, new) = with_home(&store, "Mira");

    assert_ne!(first, second, "two assistants");
    assert_ne!(old, new, "and two folders");
    assert_eq!(last_part(&old), last_part(&new), "that end in the same name");
    assert_eq!(named(&store, &old).as_deref(), Some("Ada"), "the first is called by the name it has now");
    assert_eq!(named(&store, &new).as_deref(), Some("Mira"), "and the second by its own: the last part of the path tells them apart no more than it tells the first its name");
}

#[test]
fn a_folder_whose_assistant_was_put_away_is_still_its_and_one_that_was_let_go_of_is_called_by_nothing_here() {
    let store = store_at(&place("home-name-gone"));
    let (id, home) = with_home(&store, "Mira");

    store.archive(&id, seen(&store, &id)).expect("put away");
    assert_eq!(named(&store, &home).as_deref(), Some("Mira"), "an assistant that is put away is the folder's all the same: its sessions are in the lists");
    // Brought back under another name: the folder follows it.
    store.restore(&id, seen(&store, &id), Some("Robin")).expect("brought back");
    assert_eq!(named(&store, &home).as_deref(), Some("Robin"), "brought back with a new name, it is the new name");

    store.archive(&id, seen(&store, &id)).expect("put away again");
    store.let_go(&id, seen(&store, &id)).expect("let go of");
    assert_eq!(named(&store, &home), None, "nothing is left to ask: the list says what the disk says");
    assert!(home.is_dir(), "and the folder itself is not touched");
}

#[test]
fn a_folder_of_its_own_of_an_assistant_that_this_file_never_held_is_called_by_nothing_here() {
    let id = format!("asst-{}", "1".repeat(32));
    let home = PathBuf::from("/data").join("assistant-homes").join(&id).join("Mira");
    assert_eq!(owner_of_home(&home.to_string_lossy()), AssistantId::parse(&id), "the folder says whose it is");
    assert_eq!(empty().home_name(&home), None, "a file with no such assistant has no name for it");
    let store = store_at(&place("home-name-other"));
    let (_, own) = with_home(&store, "Mira");
    assert_eq!(named(&store, &home), None, "and neither has one that holds other assistants");
    assert_eq!(named(&store, &own).as_deref(), Some("Mira"), "which are called as they are");
}

#[test]
fn only_a_folder_made_for_an_assistant_alone_has_an_owner() {
    let id = format!("asst-{}", "a1".repeat(16));
    let under = |text: &str| owner_of_home(&text.replace("{id}", &id));
    let owner = AssistantId::parse(&id).expect("the shape of an id");
    assert_eq!(under("/data/assistant-homes/{id}/Mira"), Some(owner.clone()));
    assert_eq!(under("/data/assistant-homes/{id}/Mira with spaces"), Some(owner), "whatever the leaf is called");
    assert_eq!(under("/data/assistant-homes/{id}"), None, "the folder of the id is not the folder of its own");
    assert_eq!(under("/data/assistant-homes/{id}/Mira/notes"), None, "a folder in it is not it: nothing is said of what an agent made there");
    assert_eq!(under("/data/projects/{id}/Mira"), None, "a folder that is not in the place of the folders of their own");
    assert_eq!(under("/data/assistant-homes/ada/Mira"), None, "what stands where the id should is not the shape of one");
    assert_eq!(under("/data/assistant-homes/asst-XYZ/Mira"), None, "and neither is a word that begins as one");
    assert_eq!(under(&format!("/data/assistant-homes/{}/Mira", id.to_uppercase())), None, "ids are in lower case");
}
