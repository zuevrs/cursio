//! The tree of the Files panel and the key `show_ignored_files`: it lists what git leaves out when it was made so (`Tree::new_with`) or was told so (`set_show_ignored`), and not otherwise;
//! a tree that is told reads nothing until its open folders are read again, and then lists the other way. What a listing does with the choice is in `disk_ignored_tests`.

use super::*;

/// A folder with `.gitignore` that leaves out a folder, a kind of file and one file, and with what is never listed.
fn a_folder_with_ignored_files(name: &str) -> PathBuf {
    let dir = crate::testkit::atomic_file::kit::folder(name);
    std::fs::write(dir.join(".gitignore"), "target/\n*.log\nsecret.txt\n").unwrap();
    for folder in ["src", "target", ".git"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    for file in ["a.rs", "build.log", "secret.txt", ".DS_Store"] {
        std::fs::write(dir.join(file), "x").unwrap();
    }
    dir
}

/// The names of the lines of the tree that are files or folders, in order.
fn lines(tree: &Tree) -> Vec<String> {
    tree.rows()
        .into_iter()
        .filter_map(|row| match row {
            Row::Item { entry, .. } => Some(entry.name),
            _ => None,
        })
        .collect()
}

#[test]
fn the_tree_of_the_files_panel_lists_the_ignored_files_when_made_so_or_told_so_and_not_otherwise() {
    let dir = a_folder_with_ignored_files("files-ignored-tree");
    let plain = Tree::new(dir.clone());
    assert_eq!(lines(&plain), ["src", ".gitignore", "a.rs"], "a tree that is made as it always was leaves them out");
    assert!(!plain.show_ignored());
    let showing = Tree::new_with(dir.clone(), true);
    assert!(showing.show_ignored());
    assert!(lines(&showing).contains(&"target".to_string()) && lines(&showing).contains(&"secret.txt".to_string()), "{:?}", lines(&showing));

    // Told after it was made, a tree says so at once and lists the other way the next time its open folders are read.
    let mut tree = Tree::new(dir.clone());
    assert!(tree.set_show_ignored(true), "the choice changed");
    assert!(!tree.set_show_ignored(true), "the same choice again is no change");
    assert_eq!(lines(&tree), ["src", ".gitignore", "a.rs"], "nothing is read until the open folders are read again");
    assert!(tree.refresh(), "the listing is not what it was");
    assert!(lines(&tree).contains(&"target".to_string()) && lines(&tree).contains(&"build.log".to_string()), "{:?}", lines(&tree));
    assert!(tree.set_show_ignored(false));
    assert!(tree.refresh());
    assert_eq!(lines(&tree), ["src", ".gitignore", "a.rs"], "and back");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the lines of the project leave out is listed as itself, marked, and its folders are not read until they are opened: a search for a file is not offered what is in them.
#[test]
fn a_folder_that_is_left_out_is_listed_but_read_only_when_it_is_opened_and_no_search_is_offered_what_is_in_it() {
    let dir = a_folder_with_ignored_files("files-ignored-lazy");
    std::fs::write(dir.join("target").join("out.o"), "x").unwrap();
    let mut tree = Tree::new_with(dir.clone(), true);
    let marks = |tree: &Tree| -> Vec<(String, bool)> {
        tree.rows()
            .into_iter()
            .filter_map(|row| match row {
                Row::Item { entry, .. } => Some((entry.name, entry.ignored)),
                _ => None,
            })
            .collect()
    };
    let at_first = marks(&tree);
    assert!(at_first.contains(&("target".to_string(), true)) && at_first.contains(&("a.rs".to_string(), false)), "{at_first:?}");
    assert!(!tree.listings.contains_key(&dir.join("target")), "the folder is a line of the tree and is not read until it is opened");

    let known = tree.known_files();
    assert!(known.contains(&"a.rs".to_string()), "{known:?}");
    assert!(!known.contains(&"secret.txt".to_string()) && !known.contains(&"build.log".to_string()), "what the lines leave out is not offered to a search: {known:?}");

    tree.toggle(&dir.join("target"));
    assert!(tree.listings.contains_key(&dir.join("target")), "opened, it is read");
    assert!(marks(&tree).contains(&("out.o".to_string(), true)), "and what it holds is marked with it: {:?}", marks(&tree));
    assert!(!tree.known_files().contains(&"target/out.o".to_string()), "and not offered to a search either");
    let _ = std::fs::remove_dir_all(&dir);
}
