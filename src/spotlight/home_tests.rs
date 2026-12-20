//! What a result of Spotlight says of the folder of a Thread that Cursio made for one assistant alone: what the assistant is called now (`entries_in`), and not the name that the folder was made with and keeps on the
//! disk after a rename. Any other folder is told by its own name, as it was, and so is this one when nobody is left to ask.

use super::*;
use crate::sessions::{Past, Product};
use crate::testkit::assistants::{personal, place, store_at};
use std::path::PathBuf;

fn past(id: &str, title: &str, cwd: &str, secs_after: u64) -> Past {
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + secs_after);
    Past { product: Product::Claude, id: id.to_string(), title: title.to_string(), cwd: PathBuf::from(cwd), at, file: None, archived: false, named: false }
}

fn detail_of(listed: &[Entry], id: &str) -> String {
    listed.iter().find(|entry| entry.link.ends_with(&format!("session={id}"))).map(|entry| entry.detail.clone()).unwrap_or_default()
}

#[test]
fn a_thread_in_the_folder_of_an_assistant_is_told_by_the_name_the_assistant_has_now_and_one_that_is_gone_by_the_disks() {
    let store = store_at(&place("spotlight-home"));
    let id = store.create(personal("Mira")).expect("made");
    assert_eq!(crate::assistants::sheet::settle_home(&store, &id), Ok(true), "its folder of its own is made");
    let home = store.home_of(&id, "Mira");
    let threads = [past("home", "write the notes", &home.to_string_lossy(), 2), past("api", "fix the build", "/Users/me/work/api", 1)];

    let listed = entries_in(&threads, &store);
    assert_eq!(detail_of(&listed, "home"), "Claude Code \u{b7} Mira", "as the folder was made");

    // Renamed: the folder is where it was and still ends in the old name, and the result says the new one, in the words that find it too.
    store.rename(&id, "Robin", store.read().get(&id).expect("kept").revision).expect("renamed");
    let listed = entries_in(&threads, &store);
    assert_eq!(detail_of(&listed, "home"), "Claude Code \u{b7} Robin");
    assert_eq!(listed.iter().find(|entry| entry.name == "write the notes").map(|entry| entry.keywords.clone()), Some(vec!["Robin".to_string(), "Claude Code".to_string(), "cursio".to_string(), "Thread".to_string()]));
    assert_eq!(detail_of(&listed, "api"), "Claude Code \u{b7} api", "any other folder is told by its own name");

    // Put away and let go of: nobody is left to ask, and the folder says what the disk says of it.
    store.archive(&id, store.read().get(&id).expect("kept").revision).expect("put away");
    store.let_go(&id, store.read().get(&id).expect("kept").revision).expect("let go of");
    assert_eq!(detail_of(&entries_in(&threads, &store), "home"), "Claude Code \u{b7} Mira");
    assert!(home.parent().is_some_and(|folder| folder.is_dir()), "nothing was done to the folder");
}
