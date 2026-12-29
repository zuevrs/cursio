//! The store of a folder that is in no repository is made before the first prompt of a Thread (`warm`, `pack_thread_first_words`, b1602): the first turn made
//! it, and read every file into it, while the agent's first request for a tool waited (before b2160 the prompt waited too). These tests set what it makes against what a first turn makes (the same tree, also after a file
//! was written again with as many bytes in the second of the index), that a turn that comes while it goes on waits for it and does not begin a second read, and
//! that a folder that is a repository is left alone. They run real git in folders of their own and are skipped where there is none.

use super::*;
use crate::testkit::scratch::Scratch;
use std::sync::mpsc;
use std::time::Instant;

/// A folder with no git and a few files in it; it is taken away with the `Scratch`.
fn plain(name: &str) -> Option<(Scratch, PathBuf)> {
    crate::disk::git()?;
    let place = Scratch::new(name);
    let top = crate::os_fs::canonical(place.create()).unwrap();
    std::fs::create_dir_all(top.join("src")).unwrap();
    for (path, text) in [("a.txt", "one\n"), ("b.txt", "two\n"), ("src/c.rs", "fn c() {}\n")] {
        std::fs::write(top.join(path), text).unwrap();
    }
    Some((place, top))
}

/// A folder for the stores of a test (each store is `<id>.git` in it).
fn stores(name: &str) -> (Scratch, PathBuf) {
    let place = Scratch::new(name);
    let dir = crate::os_fs::canonical(place.create()).unwrap();
    (place, dir)
}

/// The tree that a first turn writes for the folder in the stores of `shadows`: it opens the store (and makes it where there is none) and reads the files.
fn tree_in(top: &Path, shadows: &Path) -> String {
    let repo = Repo::open_or_shadow_in(top, shadows, &Limits::default()).unwrap();
    assert!(repo.shadow);
    write_tree(&repo).unwrap().id
}

#[test]
fn the_warm_makes_the_store_and_its_index_and_no_checkpoint() {
    let Some((_plain, top)) = plain("warm-store") else { return println!("SKIPPED: git is not here") };
    let (_place, shadows) = stores("warm-stores");
    warm_in(&top, &shadows, &Limits::default());
    let store = shadow_git_dir_in(&shadows, &top);
    assert!(store.join("HEAD").is_file(), "the store is made");
    assert!(store.join("index").is_file(), "and the files are read into it: the first turn finds the index of the store known to git");
    let repo = Repo::open_or_shadow_in(&top, &shadows, &Limits::default()).unwrap();
    assert!(list_in(&repo, "pane-1").unwrap().is_empty(), "no checkpoint: nothing was asked of a turn");
    assert_eq!(repo.git().text(&["for-each-ref", "refs/cursio"]).unwrap(), "", "no ref either");
}

#[test]
fn the_tree_after_a_warm_is_the_tree_of_a_first_turn_with_none_also_for_what_changed_after_it() {
    let Some((_plain, top)) = plain("warm-same") else { return println!("SKIPPED: git is not here") };
    let ((_warm_place, warmed), (_cold_place, cold)) = (stores("warm-same-warm"), stores("warm-same-cold"));
    warm_in(&top, &warmed, &Limits::default());
    assert_eq!(tree_in(&top, &warmed), tree_in(&top, &cold), "the same files, the same tree");
    // A file that is written again with as many bytes within the second of the index cannot be told by its size and time: git reads it again and the tree has
    // the new words; a file that is made and one that is taken away are in it too.
    std::fs::write(top.join("a.txt"), "ONE\n").unwrap();
    std::fs::create_dir_all(top.join("new")).unwrap();
    std::fs::write(top.join("new/d.txt"), "made after the warm\n").unwrap();
    std::fs::remove_file(top.join("b.txt")).unwrap();
    let (_fresh_place, fresh) = stores("warm-same-fresh");
    let after = tree_in(&top, &warmed);
    assert_eq!(after, tree_in(&top, &fresh), "what changed after the warm is in the tree, as a first turn with no warm reads it");
}

#[test]
fn a_folder_that_is_a_repository_or_in_one_is_not_warmed() {
    let Some((_plain, top)) = plain("warm-git") else { return println!("SKIPPED: git is not here") };
    assert!(!has_git_above(&top), "no .git above or in it");
    std::fs::create_dir_all(top.join("src/deep")).unwrap();
    std::fs::create_dir_all(top.join(".git")).unwrap();
    assert!(has_git_above(&top), "a folder with a .git");
    assert!(has_git_above(&top.join("src/deep")), "and a folder in it");
    warm(&top, &Limits::default());
    let begun = begin_warming(&top);
    assert!(begun.is_some(), "nothing was begun for it, so the folder is not taken");
}

#[test]
fn a_turn_that_begins_while_the_warm_goes_on_waits_for_it_to_end_and_a_second_warm_does_not_begin() {
    let place = Scratch::new("warm-wait");
    let top = crate::os_fs::canonical(place.create()).unwrap();
    let end = begin_warming(&top).expect("the first is begun");
    assert!(begin_warming(&top).is_none(), "another thread is on this folder already");
    let (sent, heard) = mpsc::channel();
    let waiter = {
        let top = top.clone();
        std::thread::spawn(move || {
            sent.send(()).unwrap();
            wait_for_warm(&top, &Limits::default());
            Instant::now()
        })
    };
    heard.recv().unwrap();
    // Whatever the waiter has done by now it cannot be done before the warm lets go: it is woken by that and by nothing else (its own limit is a minute).
    let released = Instant::now();
    drop(end);
    let returned = waiter.join().unwrap();
    assert!(returned >= released, "the turn went on before the warm was over");
    assert!(begin_warming(&top).is_some(), "and the folder is free again");
}
