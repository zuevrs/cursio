//! The list of files that an `@` in a Thread offers is made by a walk of the folder the agent works in, up to a hundred thousand names. A Thread whose folder is the person's home (the
//! first Thread of a person who has chosen no project is there) walked the Mail, the Photos and the caches of every program, and on a Mac the folders of Documents, Desktop and
//! Downloads each asked the person for leave in the name of a window that had only been typed an `@` into. The home and the folders that hold it are not walked: what an `@` names there
//! is what one folder has (`entries_one_level`), and one folder deeper for each name that the person types.

use super::*;
use crate::testkit::scratch;

#[test]
fn the_home_and_the_folders_that_hold_it_are_too_wide_to_walk_and_a_folder_in_it_is_not() {
    let home = Path::new("/Users/person");
    for root in ["/Users/person", "/Users/person/", "/Users", "/", ""] {
        assert!(too_wide_to_index(Path::new(root), home), "{root:?} holds the home");
    }
    for root in ["/Users/person/Projects/app", "/Users/person/Library", "/Users/person/Documents", "/Users/other", "/Users/personal", "/tmp/work"] {
        assert!(!too_wide_to_index(Path::new(root), home), "{root:?} is a folder to look in");
    }
}

#[test]
fn a_root_that_is_too_wide_gives_the_entries_of_one_folder_and_one_folder_deeper_for_each_name_typed() {
    let root = scratch::fresh("wide-one-level");
    for path in ["a.txt", "docs/b.txt", "docs/deep/c.txt", "docs/deep/more/d.txt", "src/main.rs"] {
        let at = root.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, "x\n").unwrap();
    }
    let sorted = |(mut files, mut folders): (Vec<String>, Vec<String>)| {
        files.sort();
        folders.sort();
        (files, folders)
    };
    let strings = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    let at_root = sorted(entries_one_level(&root, "").expect("the root is read"));
    assert_eq!(at_root, (strings(&["a.txt"]), strings(&["docs", "src"])), "the entries of the root and no more: nothing of what is below them");
    let in_docs = sorted(entries_one_level(&root, "docs/").expect("a folder of the root is read"));
    assert_eq!(in_docs, (strings(&["docs/b.txt"]), strings(&["docs/deep"])), "one folder deeper by its name and a slash, each entry by its path from the root");
    let deeper = sorted(entries_one_level(&root, "docs/deep/").expect("and one more"));
    assert_eq!(deeper, (strings(&["docs/deep/c.txt"]), strings(&["docs/deep/more"])));
}

#[test]
fn what_is_typed_cannot_take_the_read_out_of_the_root_or_to_what_is_no_folder() {
    let root = scratch::fresh("wide-one-level-out");
    std::fs::create_dir_all(root.join("inside")).unwrap();
    std::fs::write(root.join("file.txt"), "x\n").unwrap();
    for dir in ["../", "inside/../", "/", "/etc/", "inside//", "./", "nope/", "file.txt/"] {
        assert_eq!(entries_one_level(&root, dir), None, "{dir:?} is no folder of the root to read");
    }
}
