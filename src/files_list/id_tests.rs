//! What a row of the tree is told apart from the others by (`id_of`): the path of the file or folder. A name that is not text (a Windows name with half of a pair of UTF-16 units, a Unix one
//! with a byte that is no UTF-8) is shown with a replacement character in the place of what it has that is not text, so two such names have the same letters to show and must not have the
//! same id: a row that shares its id with another is picked, opened and marked together with it.

use super::*;
use std::ffi::OsString;

/// A path whose last name is `a`, a piece that is no text, and `b`: `which` tells two such names apart.
#[cfg(windows)]
fn not_text(which: u16) -> PathBuf {
    use std::os::windows::ffi::OsStringExt as _;
    PathBuf::from(r"C:\work").join(OsString::from_wide(&[u16::from(b'a'), 0xD800 + which, u16::from(b'b')]))
}

#[cfg(unix)]
fn not_text(which: u8) -> PathBuf {
    use std::os::unix::ffi::OsStringExt as _;
    PathBuf::from("/work").join(OsString::from_vec(vec![b'a', 0xFF - which, b'b']))
}

#[test]
fn two_names_that_are_not_text_do_not_share_an_id_and_the_same_name_has_the_same_id_every_time() {
    let (one, two) = (not_text(0), not_text(1));
    assert_eq!(one.to_string_lossy(), two.to_string_lossy(), "what is shown of the two is the same");
    assert_ne!(id_of(&one), id_of(&two), "and they are two rows");
    assert_eq!(id_of(&one), id_of(&one.clone()), "a row keeps its id: it is told again by every look at the tree");
    assert!(id_of(&one).to_string().starts_with(&*one.to_string_lossy()), "the id still begins with the words of the path");
}

#[test]
fn a_name_that_is_text_is_its_own_id_as_it_always_was() {
    for text in ["/p/src/main.rs", "/p/\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}/\u{1F980}.rs", "relative/a b.txt"] {
        assert_eq!(id_of(Path::new(text)).to_string(), text);
    }
    assert_eq!(id_of(Path::new("")).to_string(), "");
}

/// A name with a line break or a tab in it is one line in the tree, as a sign of a return or of a tab and not as the mark that says text could not be decoded, and
/// the row is still told apart (and acted on) by the name it really has.
#[test]
fn a_name_with_a_break_or_a_tab_is_a_label_of_one_line_and_its_id_keeps_the_name_it_has() {
    use crate::files::Entry;
    let name = "two\nlines\tof it.md";
    let path = Path::new("/p").join(name);
    let rows = [Row::Item { entry: Entry { name: name.into(), path: path.clone(), dir: false, link: false, target: None, ignored: false }, depth: 0, open: false }];
    let items = items(&rows, Path::new("/p"));
    let label = items[0].label.to_string();
    assert!(!label.chars().any(|ch| ch.is_control() || ch == '\u{fffd}'), "{label:?}");
    assert_eq!(label.chars().count(), name.chars().count());
    assert_eq!(items[0].id.to_string(), id_of(&path).to_string());
    assert!(items[0].id.to_string().ends_with(name), "the id is the path with its real name in it: {:?}", items[0].id);
}

/// The rows that stand for a folder with nothing to show are told from the folder by what they say, and two folders that are not text have rows of their own too.
#[test]
fn the_rows_that_stand_in_for_what_a_folder_has_are_told_apart_for_folders_that_are_not_text() {
    use crate::files::Entry;
    let entry = |path: PathBuf| Row::Item { entry: Entry { name: "a\u{FFFD}b".into(), path, dir: true, link: false, target: None, ignored: false }, depth: 0, open: false };
    let rows = [entry(not_text(0)), entry(not_text(1))];
    let items = items(&rows, Path::new("/"));
    let mut ids: Vec<String> = items.iter().flat_map(|item| std::iter::once(item.id.to_string()).chain(item.children.iter().map(|child| child.id.to_string()))).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 4, "two folders and the two rows that say they are shut: {ids:?}");
}
