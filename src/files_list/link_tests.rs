//! A link in the Files tree: a link to a folder is no folder there (it has no arrow and is not opened), and its row says that it is a link. What the rows are told of it is read here:
//! which of them `looks` says are links, that a row that becomes one is not the picture of the rows that it was (`signature`), that the link of an entry of another computer reaches
//! its row as one of this computer's does, and that the mark takes room from the name as git's letter does. How the mark is drawn is read in `link_mark_tests`.

use super::*;
use crate::files::Entry;

fn row(path: &str, dir: bool, link: bool) -> Row {
    let name = path.rsplit('/').next().unwrap().to_string();
    Row::Item { entry: Entry { path: PathBuf::from(path), name, dir, link, ignored: false }, depth: 0, open: false }
}

#[test]
fn the_rows_of_links_are_told_to_be_links_and_no_others_and_a_link_is_no_folder() {
    let tree = Files::far(PathBuf::from("/p"));
    let rows = vec![row("/p/src", true, false), row("/p/to-src", false, true), row("/p/a.txt", false, false), row("/p/b.txt", false, true)];
    let looked = looks(&tree, &rows);
    let mut linked: Vec<String> = looked.iter().filter(|(_, look)| look.link).map(|(id, _)| id.to_string()).collect();
    linked.sort();
    assert_eq!(linked, ["/p/b.txt", "/p/to-src"]);
    assert_eq!(looked.len(), 2, "a row that is no link and has no mark has no look at all");
    let made = items(&rows, Path::new("/p"));
    let is_folder = |id: &str| made.iter().find(|item| item.id == id).map(|item| item.is_folder());
    assert_eq!((is_folder("/p/src"), is_folder("/p/to-src")), (Some(true), Some(false)), "a link to a folder has no arrow and is not opened");
}

#[test]
fn a_row_that_turns_into_a_link_is_not_the_picture_of_the_rows_that_it_was() {
    let tree = Files::far(PathBuf::from("/p"));
    let signature_of = |link: bool| signature(&tree, &[row("/p/docs", false, link)], None, false);
    assert_ne!(signature_of(false), signature_of(true), "a file replaced by a link of the same name is drawn again");
    assert_eq!(signature_of(true), signature_of(true));
}

#[test]
fn a_link_of_another_computer_reaches_its_row_as_one_of_this_computer_does() {
    let root = PathBuf::from("/cursio/far/away/app");
    let item = |name: &str, dir: bool, link: bool| crate::far::Item { name: name.into(), dir, link };
    let told = crate::far::Told { items: vec![item("src", true, false), item("docs", false, true), item("notes.md", false, false)], ..crate::far::Told::default() };
    let mut tree = Files::far(root.clone());
    assert!(tree.fill(&root, told.listing(&root)));
    let rows = tree.rows();
    let looked = looks(&tree, &rows);
    let link_of = |name: &str| {
        rows.iter().find_map(|row| match row {
            Row::Item { entry, .. } if entry.name == name => Some(looked.get(&id_of(&entry.path)).is_some_and(|look| look.link)),
            _ => None,
        })
    };
    assert_eq!((link_of("src"), link_of("docs"), link_of("notes.md")), (Some(false), Some(true), Some(false)));
}

#[test]
fn the_mark_of_a_link_takes_the_room_of_a_name_that_the_letter_of_git_takes_and_a_row_that_is_no_link_loses_none() {
    // A row that is no link has the whole panel; a panel whose width is not known stays so for a link too, and nothing is cut.
    assert_eq!(name_panel(260.0, false), 260.0);
    assert_eq!(name_panel(0.0, true), 0.0);
    // A link has less, by what git's letter would take: the two marks have the one box.
    assert!(name_panel(260.0, true) < 260.0);
    assert_eq!(name_room(name_panel(260.0, true), 2, 0.0), name_room(260.0, 2, design::XS + MARK_BOX));
    // A link that has git's letter as well has the room of both, and a panel too narrow for them leaves the name none.
    assert_eq!(name_room(name_panel(260.0, true), 2, design::XS + MARK_BOX), name_room(260.0, 2, 2.0 * (design::XS + MARK_BOX)));
    assert_eq!(name_room(name_panel(40.0, true), 5, 0.0), 0.0);
}
