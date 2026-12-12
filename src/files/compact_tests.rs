//! A folder that holds one folder alone, and that one another, is one line of the tree, `a/b/c`, and not a line for each (b5190, as Cursor draws a chain of folders). The line is the last
//! folder of the chain: that is the one it opens and shuts, and the one a path in the middle of the chain is shown on.

use super::*;
use crate::testkit::scratch::Scratch;
use std::fs;

/// The lines as words: a `/` after a folder, a `-` after one that is open, two spaces for each step down.
pub(super) fn names(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            Row::Item { entry, depth, open } => format!("{}{}{}", "  ".repeat(*depth), entry.name, if entry.dir { if *open { "/-" } else { "/" } } else { "" }),
            Row::More { count, depth } => format!("{}+{count}", "  ".repeat(*depth)),
            Row::Waiting { depth } => format!("{}...", "  ".repeat(*depth)),
            Row::Shut { depth, .. } => format!("{}(shut)", "  ".repeat(*depth)),
        })
        .collect()
}

/// `a/b/c` with two files in `c`, and `z.txt` beside `a`: the folders `a` and `b` have one folder each and nothing else.
pub(super) fn chain(name: &str) -> Scratch {
    let scratch = Scratch::new(name);
    let dir = scratch.create().to_path_buf();
    fs::create_dir_all(dir.join("a/b/c")).unwrap();
    fs::write(dir.join("a/b/c/one.txt"), "").unwrap();
    fs::write(dir.join("a/b/c/two.txt"), "").unwrap();
    fs::write(dir.join("z.txt"), "").unwrap();
    scratch
}

#[test]
fn a_chain_of_folders_with_one_folder_each_is_one_line_once_the_first_is_opened() {
    let scratch = chain("compact-line");
    let dir = scratch.to_path_buf();
    let mut tree = Tree::new(dir.clone());
    assert_eq!(names(&tree.rows()), ["a/", "z.txt"], "what has not been read is not known to be a chain");
    tree.toggle(&dir.join("a"));
    assert_eq!(names(&tree.rows()), ["a/b/c/-", "  one.txt", "  two.txt", "z.txt"], "the opening of `a` lands on what is in `a/b/c`");
    assert!(tree.is_open(&dir.join("a/b")) && tree.is_open(&dir.join("a/b/c")), "the folders of the chain are open");
    // The last folder of the chain is what the line opens and shuts.
    tree.toggle(&dir.join("a/b/c"));
    assert_eq!(names(&tree.rows()), ["a/b/c/", "z.txt"]);
    tree.toggle(&dir.join("a/b/c"));
    assert_eq!(names(&tree.rows()), ["a/b/c/-", "  one.txt", "  two.txt", "z.txt"]);
}

#[test]
fn a_line_that_was_shut_stays_shut_when_the_folders_are_read_again() {
    let scratch = chain("compact-stays");
    let dir = scratch.to_path_buf();
    let mut tree = Tree::new(dir.clone());
    tree.toggle(&dir.join("a"));
    tree.toggle(&dir.join("a/b/c"));
    assert!(!tree.refresh(), "nothing changed on the disk");
    assert_eq!(names(&tree.rows()), ["a/b/c/", "z.txt"], "the reading does not open the chain again");
    // A second thing in `b` ends the chain at `b`: the lines are what the folders' own states say, and `c` was shut.
    fs::write(dir.join("a/b/extra.txt"), "").unwrap();
    assert!(tree.refresh());
    assert_eq!(names(&tree.rows()), ["a/b/-", "  c/", "  extra.txt", "z.txt"]);
}

#[test]
fn a_folder_with_more_than_one_thing_in_it_is_not_joined_to_the_one_inside_it() {
    let scratch = Scratch::new("compact-two");
    let dir = scratch.create().to_path_buf();
    fs::create_dir_all(dir.join("src/ui/deep")).unwrap();
    fs::write(dir.join("src/lib.rs"), "").unwrap();
    fs::create_dir_all(dir.join("docs/one")).unwrap();
    fs::create_dir_all(dir.join("docs/two")).unwrap();
    fs::write(dir.join("docs/one/a.md"), "").unwrap();
    fs::write(dir.join("docs/two/b.md"), "").unwrap();
    let mut tree = Tree::new(dir.clone());
    tree.toggle(&dir.join("src"));
    tree.toggle(&dir.join("docs"));
    // `src` has a file beside its folder, `docs` has two folders: neither is a chain. `ui` has one folder in it, but is not read until it is opened, and so is not known to be a chain yet.
    assert_eq!(names(&tree.rows()), ["docs/-", "  one/", "  two/", "src/-", "  ui/", "  lib.rs"]);
    tree.toggle(&dir.join("src/ui"));
    assert_eq!(names(&tree.rows()), ["docs/-", "  one/", "  two/", "src/-", "  ui/deep/-", "  lib.rs"], "opened, it is one line with the empty `deep` it holds");
}

#[test]
fn a_root_that_holds_one_folder_shows_it_shut_as_it_always_did() {
    let scratch = Scratch::new("compact-root");
    let dir = scratch.create().to_path_buf();
    fs::create_dir_all(dir.join("a/b")).unwrap();
    fs::write(dir.join("a/b/one.txt"), "").unwrap();
    let mut tree = Tree::new(dir.clone());
    // The root is open as the first level of the project, and no person opened it: the chain begins at a folder that was opened.
    assert_eq!(names(&tree.rows()), ["a/"]);
    assert!(!tree.is_open(&dir.join("a")));
    tree.toggle(&dir.join("a"));
    assert_eq!(names(&tree.rows()), ["a/b/-", "  one.txt"]);
}

#[test]
fn a_path_in_the_middle_of_a_chain_is_on_the_line_of_the_chain() {
    let scratch = chain("compact-where");
    let dir = scratch.to_path_buf();
    let mut tree = Tree::new(dir.clone());
    tree.toggle(&dir.join("a"));
    let line = dir.join("a/b/c");
    for inside in ["a", "a/b", "a/b/c"] {
        assert_eq!(tree.shown_as(&dir.join(inside)), line, "{inside}");
        assert_eq!(tree.line_of(&dir.join(inside)), Some(0), "{inside}");
    }
    assert_eq!(tree.shown_as(&dir.join("z.txt")), dir.join("z.txt"));
    assert_eq!(tree.line_of(&dir.join("a/b/c/one.txt")), Some(1));
    assert_eq!(tree.line_of(&dir.join("z.txt")), Some(3));
}

#[test]
fn the_folder_of_a_pane_in_the_middle_of_a_chain_is_revealed_as_the_whole_line() {
    let scratch = chain("compact-reveal");
    let dir = scratch.to_path_buf();
    let mut tree = Tree::new(dir.clone());
    tree.reveal(&dir.join("a/b"));
    assert_eq!(names(&tree.rows()), ["a/b/c/-", "  one.txt", "  two.txt", "z.txt"]);
}

/// What a folder on another computer holds, as the listing of it says: a name with a `/` after it is a folder.
fn told(names: &[&str], at: &Path) -> Listing {
    let entries = names
        .iter()
        .map(|name| match name.strip_suffix('/') {
            Some(folder) => Entry { path: at.join(folder), name: folder.to_string(), dir: true, link: false, target: None, ignored: false },
            None => Entry { path: at.join(name), name: name.to_string(), dir: false, link: false, target: None, ignored: false },
        })
        .collect();
    Listing { entries, more: 0, shut: None }
}

#[test]
fn a_folder_that_comes_from_another_computer_with_one_folder_in_it_opens_that_one_to_be_asked_for() {
    let root = PathBuf::from("/cursio/far/away/app");
    let mut tree = Tree::far(root.clone());
    assert!(tree.fill(&root, told(&["a/", "z.txt"], &root)));
    assert!(tree.take_opened().is_empty(), "the root has two things in it");
    tree.toggle(&root.join("a"));
    assert!(tree.fill(&root.join("a"), told(&["b/"], &root.join("a"))));
    assert_eq!(tree.take_opened(), [root.join("a/b")], "the folder that `a` holds alone is open and has to be asked for");
    assert_eq!(tree.wanted(), [root.clone(), root.join("a"), root.join("a/b")]);
    assert_eq!(names(&tree.rows()), ["a/b/-", "  ...", "z.txt"], "one line, and it waits for what is in it");
    assert!(tree.fill(&root.join("a/b"), told(&["c.txt", "d.txt"], &root.join("a/b"))));
    assert!(tree.take_opened().is_empty());
    assert_eq!(names(&tree.rows()), ["a/b/-", "  c.txt", "  d.txt", "z.txt"]);
}

#[test]
fn a_folder_with_more_in_it_than_is_listed_is_not_taken_for_a_folder_that_holds_one_alone() {
    let root = PathBuf::from("/cursio/far/away/app");
    let mut tree = Tree::far(root.clone());
    assert!(tree.fill(&root, told(&["a/", "z.txt"], &root)));
    tree.toggle(&root.join("a"));
    let mut cut = told(&["b/"], &root.join("a"));
    cut.more = 3;
    assert!(tree.fill(&root.join("a"), cut));
    assert!(tree.take_opened().is_empty());
    assert_eq!(names(&tree.rows()), ["a/-", "  b/", "  +3", "z.txt"]);
}

#[test]
fn a_link_to_a_folder_that_a_folder_holds_alone_is_a_line_of_its_own_and_opens_when_asked_one_level_at_a_time() {
    let root = PathBuf::from("/cursio/far/away/app");
    let mut tree = Tree::far(root.clone());
    assert!(tree.fill(&root, told(&["a/", "z.txt"], &root)));
    tree.toggle(&root.join("a"));
    let link = Entry { path: root.join("a/to-ui"), name: "to-ui".into(), dir: true, link: true, target: Some("../../ui".into()), ignored: false };
    assert!(tree.fill(&root.join("a"), Listing { entries: vec![link], more: 0, shut: None }));
    assert!(tree.take_opened().is_empty(), "a link is not opened by itself, as the one folder that a folder holds is");
    assert_eq!(names(&tree.rows()), ["a/-", "  to-ui/", "z.txt"], "the link has a line of its own under `a`, where its target is shown, and the two are not one line");
    // It opens when it is asked to, one level, as a folder does.
    tree.toggle(&root.join("a/to-ui"));
    assert!(tree.fill(&root.join("a/to-ui"), told(&["x.rs"], &root.join("a/to-ui"))));
    assert_eq!(names(&tree.rows()), ["a/-", "  to-ui/-", "    x.rs", "z.txt"]);
}
