//! What the pointer rests on, for Quick Look: which link of the screen is a thing to look at (a file that is there, a `file:` address of one, a web address), the files of a press
//! with the one under the pointer first, and what a line of the menu calls the target. No program is started.

use super::*;
use crate::links::{FileAt, Link};
use crate::search::Match;
use alacritty_terminal::index::{Column, Line, Point as Cell};

fn link(uri: &str, file: Option<FileAt>) -> Link {
    Link { uri: uri.to_string(), span: Match { start: Cell::new(Line(0), Column(0)), end: Cell::new(Line(0), Column(1)) }, file }
}

fn path(name: &str) -> PathBuf {
    PathBuf::from(format!("/work/{name}"))
}

#[test]
fn a_link_is_a_thing_to_look_at_when_it_is_a_file_that_is_there_or_a_web_address_and_nothing_else_is() {
    let root = crate::testkit::scratch::Scratch::new("quick-look-target");
    root.create();
    let file = root.join("notes.md");
    std::fs::write(&file, "x").expect("a file in a scratch folder");
    let written = link("notes.md", Some(FileAt { path: file.clone(), line: Some(3), column: None }));
    assert_eq!(target_of(&written), Some(Target::File(file.clone())), "a path that the screen wrote and that names a file that is there");
    assert_eq!(target_of(&link(&crate::testkit::file_address(&file), None)), Some(Target::File(file)), "a `file:` address of it, as `ls --hyperlink` writes");
    assert_eq!(target_of(&link("file:///no/such/folder/for/this/test.md", None)), None, "a file that is not there is nothing");
    assert_eq!(target_of(&link("https://example.com/docs", None)), Some(Target::Web("https://example.com/docs".to_string())));
    assert_eq!(target_of(&link("HTTP://example.com", None)), Some(Target::Web("HTTP://example.com".to_string())), "the scheme is told by its letters, not their case");
    for address in ["mailto:me@example.com", "ftp://example.com/pub", "shortcuts://run-shortcut?name=x", "notes.md"] {
        assert_eq!(target_of(&link(address, None)), None, "{address} has nothing to look at");
    }
}

#[test]
fn the_file_that_the_pointer_is_on_goes_first_and_is_never_dropped_by_the_most_that_a_press_shows() {
    let names: Vec<PathBuf> = ["a", "b", "c"].iter().map(|name| path(name)).collect();
    assert_eq!(pointed_first(names.clone(), None), names, "no pointer, no change");
    assert_eq!(pointed_first(names.clone(), Some(&path("b"))), [path("b"), path("a"), path("c")], "one of the files of the screen moves to the front, each still once");
    assert_eq!(pointed_first(names.clone(), Some(&path("a"))), names, "the one that is first stays");
    assert_eq!(pointed_first(names.clone(), Some(&path("z"))), [path("z"), path("a"), path("b"), path("c")], "one that the screen's words did not list (a link that a program marked) is added");
    let many: Vec<PathBuf> = (0..MOST).map(|number| path(&format!("f{number}"))).collect();
    let shown = pointed_first(many.clone(), Some(&path("z")));
    assert_eq!((shown.len(), shown.first(), shown.last()), (MOST, Some(&path("z")), Some(&many[MOST - 2])), "the press still shows no more than it may, and the last of the others is the one that is left out");
}

#[test]
fn a_line_of_the_menu_calls_a_file_by_its_name_and_a_page_by_its_host_and_the_end_of_its_path_cut_where_it_is_long() {
    assert_eq!(name_of(&Target::File(path("notes.md"))), "notes.md");
    assert_eq!(name_of(&Target::Web("https://example.com".to_string())), "example.com", "no path, the host alone");
    assert_eq!(name_of(&Target::Web("https://example.com/?q=1#top".to_string())), "example.com", "a query and a mark are not a page's name");
    assert_eq!(name_of(&Target::Web("https://example.com/a/b?c=d#e".to_string())), "example.com/a/b", "two pieces of path are said whole");
    assert_eq!(name_of(&Target::Web("https://github.com/owner/repo/pull/5".to_string())), "github.com/\u{2026}/5", "a longer path is its host and its last piece, so that two pages of one site are not the same line");
    assert_eq!(name_of(&Target::Web("http://localhost:3000/".to_string())), "localhost:3000", "the port stays: it says which of the servers");
    assert_eq!(name_of(&Target::Web("https://me:secret@example.com/x".to_string())), "example.com/x", "a login in the address is not said");
    let long = "a".repeat(40);
    let cut = name_of(&Target::File(path(&long)));
    assert_eq!(cut, format!("{}\u{2026}", "a".repeat(27)), "twenty-seven letters and an ellipsis");
    assert_eq!(name_of(&Target::File(path(&"a".repeat(28)))).chars().count(), 28, "twenty-eight letters are whole");
}
