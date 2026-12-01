//! A file of servers that holds more than the library keeps (a hand edit, or a longer list that another copy of the app kept): the ones past the bound are not listed, and
//! changing one that is listed does not write the file again without them.

use super::*;
use crate::atomic_file::kit;

/// A library whose file has three servers more than the library keeps.
fn crowded(name: &str) -> (PathBuf, Library) {
    let dir = kit::folder(name);
    let library = Library::at(dir.join("lib"));
    let file = ServerFile { servers: (0..MAX_SERVERS + 3).map(|ix| Server::stdio(&format!("srv-{ix:03}"), "tool", &[])).collect() };
    std::fs::create_dir_all(library.servers_file().parent().unwrap()).unwrap();
    std::fs::write(library.servers_file(), toml::to_string(&file).unwrap()).unwrap();
    (dir, library)
}

/// The names that stand in the file itself, listed or not.
fn names_in_the_file(library: &Library) -> Vec<String> {
    let file: ServerFile = toml::from_str(&std::fs::read_to_string(library.servers_file()).unwrap()).unwrap();
    file.servers.into_iter().map(|server| server.name).collect()
}

#[test]
fn the_list_shows_what_the_library_keeps_and_no_more() {
    let (dir, library) = crowded("library-servers-past-list");
    let shown = library.servers().unwrap().len();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(shown, MAX_SERVERS);
}

#[test]
fn a_server_taken_away_leaves_the_ones_past_the_bound_in_the_file() {
    let (dir, library) = crowded("library-servers-past-remove");
    library.remove_server("srv-000").unwrap();
    let names = names_in_the_file(&library);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(names.len(), MAX_SERVERS + 2, "one is gone and no other");
    assert_eq!(names.last().map(String::as_str), Some("srv-202"), "the last of them is still there");
}

#[test]
fn a_server_that_is_edited_leaves_the_ones_past_the_bound_in_the_file() {
    let (dir, library) = crowded("library-servers-past-edit");
    library.add_server(Server::stdio("srv-005", "other", &[]), true).unwrap();
    let names = names_in_the_file(&library);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(names.len(), MAX_SERVERS + 3, "none is lost");
    assert_eq!(names.last().map(String::as_str), Some("srv-202"));
}

#[test]
fn a_server_that_is_new_is_refused_when_the_library_is_full() {
    let (dir, library) = crowded("library-servers-past-new");
    let before = std::fs::read(library.servers_file()).unwrap();
    let why = library.add_server(Server::stdio("one-more", "tool", &[]), false).unwrap_err();
    let after = std::fs::read(library.servers_file()).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(why.contains("take some away first"), "{why}");
    assert_eq!(after, before, "and the file is as it was");
}
