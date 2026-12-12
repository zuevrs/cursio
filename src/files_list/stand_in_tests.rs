//! A row that stands where no file is (the note of a folder with nothing in it, "and 40 more", "Reading...") is told from a file by its id. A name on a Unix may hold any mark
//! but `/` and the zero, so a file whose name has the mark that once went between a folder and its note is still a file, and a note is still not one.

use super::*;
use crate::files::Entry;

fn item(path: &str, depth: usize, dir: bool, open: bool) -> Row {
    let name = path.rsplit('/').next().unwrap().to_string();
    Row::Item { entry: Entry { path: PathBuf::from(path), name, dir, link: false, target: None, ignored: false }, depth, open }
}

#[test]
fn a_file_whose_name_has_the_unit_separator_is_a_file_and_the_notes_around_it_are_not() {
    let odd = "/p/dir/a\u{1f}b.txt";
    let rows = vec![
        item("/p/dir", 0, true, true),
        item(odd, 1, false, false),
        Row::More { count: 3, depth: 1 },
        Row::Waiting { depth: 1 },
        item("/p/shut", 0, true, false),
        item("/p/empty", 0, true, true),
    ];
    let items = items(&rows, Path::new("/p"));
    let dir = &items[0];
    assert_eq!(dir.children[0].id.as_ref(), odd);
    assert!(is_path(&dir.children[0].id), "a name with the mark in it is a file");
    assert!(!is_path(&dir.children[1].id) && !is_path(&dir.children[2].id), "the notes of more files and of a wait are not files");
    assert!(!is_path(&items[1].children[0].id), "the note of a shut folder is not a file");
    assert!(!is_path(&items[2].children[0].id), "the note of an empty folder is not a file");
}

#[test]
fn a_file_whose_name_is_the_mark_and_the_word_of_a_note_is_still_a_file() {
    for note in ["empty", "shut", "more", "waiting"] {
        let odd = format!("/p/dir/\u{1f}{note}");
        let rows = vec![item("/p/dir", 0, true, true), item(&odd, 1, false, false)];
        let items = items(&rows, Path::new("/p"));
        assert!(is_path(&items[0].children[0].id), "{note}");
    }
}
