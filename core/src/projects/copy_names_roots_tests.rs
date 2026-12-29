//! What a list that says the copy of each of its rows (`CopyNames`) asks of the disk for the roots of the copies: where the links of a root lead is followed once for the list, and a folder that lies in
//! a copy as it is spelled follows none, so that the asks of a hundred rows in a hundred copies are not ten thousand looks at the disk.

use super::copy_names_tests::{a_project, base, make_copy};
use super::*;
use std::fs;

/// How many places the list has followed to their real path so far: the roots of the copies, and a folder that no copy held as it is spelled.
fn followed(names: &CopyNames) -> usize {
    let kept = names.kept.borrow();
    let roots = kept.roots.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    roots.followed
}

#[test]
fn the_links_of_each_root_are_followed_once_for_all_the_rows_of_the_list() {
    let dir = base("copy-names-roots");
    let app = a_project(&dir);
    let copies: Vec<PathBuf> = (0..40).map(|n| dir.join(format!("task-{n:02}"))).collect();
    for copy in &copies {
        make_copy(&app, copy);
    }
    let outside: Vec<PathBuf> = (0..10).map(|n| dir.join(format!("elsewhere-{n}")).join("src")).collect();
    for folder in &outside {
        fs::create_dir_all(folder).unwrap();
    }
    let names = CopyNames::new(&app);

    for copy in &copies {
        let inside = copy.join("src");
        assert!(names.name_in(&inside).is_some(), "{} is in a copy", inside.display());
        assert_eq!(names.name_in(&inside), copy_name_in(&app, &inside), "{}", inside.display());
    }
    for folder in &outside {
        assert_eq!(names.name_in(folder), None, "{} is in no copy", folder.display());
    }
    // A look for each root, one for each folder at most: held against each copy in turn, a folder asked about made a look for every copy before the one that holds it (two thousand and more here).
    let most = copies.len() + copies.len() + outside.len();
    let made = followed(&names);
    assert!(made <= most, "{} copies and {} folders followed {made} places, and not more than {most}", copies.len(), copies.len() + outside.len());
}

#[test]
fn a_folder_in_a_copy_as_it_is_spelled_follows_no_link() {
    let dir = base("copy-names-roots-spelled");
    let (app, copy) = (a_project(&dir), dir.join("fix-one"));
    make_copy(&app, &copy);
    let names = CopyNames::new(&app);

    assert_eq!(names.name_in(&copy.join("src")).as_deref(), Some("fix-one"));
    assert_eq!(followed(&names), 0, "the folder lies in the copy by its words: no link of it or of the root is followed");
}

#[test]
fn what_was_followed_is_kept_for_the_copies_and_let_go_with_them() {
    let dir = base("copy-names-roots-kept");
    let (app, first, second) = (a_project(&dir), dir.join("fix-one"), dir.join("fix-two"));
    let (one, two) = (dir.join("elsewhere").join("one"), dir.join("elsewhere").join("two"));
    for folder in [&one, &two] {
        fs::create_dir_all(folder).unwrap();
    }
    make_copy(&app, &first);
    let names = CopyNames::new(&app);

    assert_eq!(names.name_in(&one), None);
    assert_eq!(followed(&names), 2, "the folder, and the root of the one copy that it was held against");
    assert_eq!(names.name_in(&two), None);
    assert_eq!(followed(&names), 3, "the root was followed already: only the second folder is");

    make_copy(&app, &second);
    names.refresh();
    assert_eq!(followed(&names), 0, "the copies are not the ones that were followed: what was kept for them goes with them");
    assert_eq!(names.name_in(&one), None);
    assert_eq!(followed(&names), 3, "the folder, and the roots of the two copies, each once");
    assert_eq!(names.name_in(&second.join("src")).as_deref(), Some("fix-two"));
}

#[cfg(unix)]
#[test]
fn a_folder_that_reaches_a_copy_by_a_link_is_in_the_copy_as_before() {
    let dir = base("copy-names-roots-link");
    let (app, copy, other) = (a_project(&dir), dir.join("fix-one"), dir.join("fix-two"));
    make_copy(&app, &other);
    make_copy(&app, &copy);
    let link = dir.join("shortcut");
    std::os::unix::fs::symlink(&copy, &link).unwrap();
    let names = CopyNames::new(&app);

    let through = link.join("src");
    assert_eq!(names.name_in(&through).as_deref(), Some("fix-one"), "the links of the folder lead into the copy");
    assert_eq!(names.name_in(&through), copy_name_in(&app, &through));
    assert!(followed(&names) <= 3, "the folder once, and the roots that it was held against once each");
}
