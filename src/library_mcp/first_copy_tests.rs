//! The copy that the Library keeps beside an agent's file at the first change it makes to it (`.cursio-backup`) is the file as it was:
//! made whole or not at all, with the mode that the file had, and on the disk before the file is replaced (`atomic_file::write`, as b54
//! did for the files of the hooks). A copy that a crash cut short would be the one that `!backup.exists()` never replaces, and a power cut
//! after the rename would take the one whole copy of what the person had (b100). Every file is in a folder of the test's own.

use super::*;
use crate::atomic_file::kit;

fn home(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-library-first-copy-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    // Spelled the way the files are found, so that paths can be compared (a temp folder is a link on a Mac).
    crate::os_fs::canonical(&path).unwrap()
}

/// A throwaway home with a Cursor folder and a library of two servers.
fn fixture(name: &str) -> (PathBuf, Folders, Library) {
    let home = home(name);
    std::fs::create_dir_all(home.join(".cursor")).unwrap();
    let library = Library::at(home.join("lib"));
    library.add_server(Server::stdio("docs", "npx", &["-y", "docs-server"]), false).unwrap();
    library.add_server(Server::remote("wiki", "https://wiki.example.com/mcp"), false).unwrap();
    (home.clone(), Folders::under(&home), library)
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[cfg(unix)]
fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// Gives the server to Cursor, and how many times the disk was waited for while that ran.
fn put(library: &Library, folders: &Folders, server: &str) -> (Vec<Line>, usize) {
    let before = kit::synced_here();
    let done = change(library, folders, Agent::Cursor, &[server.to_string()], false, false);
    (done, kit::synced_here() - before)
}

#[cfg(unix)]
#[test]
fn the_copy_of_the_first_change_is_whole_has_the_mode_of_the_file_and_is_on_the_disk_before_the_file_is_replaced() {
    let (home, folders, library) = fixture("first");
    let file = folders.cursor.join("mcp.json");
    let backup = folders.cursor.join("mcp.json.cursio-backup");
    let original = "{\n  \"theme\": \"dark\",\n  \"mcpServers\": {}\n}\n";
    std::fs::write(&file, original).unwrap();
    crate::os_fs::set_mode(&file, 0o640).unwrap();

    let (done, first) = put(&library, &folders, "docs");
    assert!(done.iter().all(|line| !line.bad), "{done:?}");
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), original, "the file as it was");
    assert_eq!(mode_of(&backup), 0o640, "the copy has the mode that the file had");
    assert_eq!(names_in(&folders.cursor), ["mcp.json", "mcp.json.cursio-backup"], "no piece of the copy is left beside them");

    // The next change leaves the first copy as it is and makes no copy to wait for. Both wait for the ledger, which is `atomic_file::write`
    // as well, so what the first waits for beyond that is the copy.
    let (done, next) = put(&library, &folders, "wiki");
    assert!(done.iter().all(|line| !line.bad), "{done:?}");
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), original, "the copy is of the file as it was before Cursio first changed it");
    assert_eq!(first - next, 1, "the copy is on the disk before the file takes its new place (the first change waited {first} times, the next {next})");
    let now: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert!(now["mcpServers"]["docs"].is_object() && now["mcpServers"]["wiki"].is_object() && now["theme"] == "dark", "{now}");
    let _ = std::fs::remove_dir_all(&home);
}

/// A Windows editor puts a byte-order mark in front of what it saves, and `os_fs::read_text` takes it off to read the file. The copy kept at the first change is the file as it
/// was, with the mark, and the file that is put back from it is that copy: what is read for the change is not what the person had.
#[cfg(windows)]
#[test]
fn a_file_saved_with_a_byte_order_mark_is_kept_and_put_back_with_it() {
    let (home, folders, library) = fixture("mark");
    let file = folders.cursor.join("mcp.json");
    let backup = folders.cursor.join("mcp.json.cursio-backup");
    let mut original = b"\xEF\xBB\xBF".to_vec();
    original.extend_from_slice(b"{\r\n  \"theme\": \"dark\",\r\n  \"mcpServers\": {}\r\n}\r\n");
    std::fs::write(&file, &original).unwrap();

    let (done, _) = put(&library, &folders, "docs");
    assert!(done.iter().all(|line| !line.bad), "{done:?}");
    assert_eq!(std::fs::read(&backup).unwrap(), original, "the copy is the file as it was, with its mark");
    let now: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert!(now["mcpServers"]["docs"].is_object() && now["theme"] == "dark", "{now}");

    let taken = change(&library, &folders, Agent::Cursor, &["docs".to_string()], true, false);
    assert!(taken.iter().all(|line| !line.bad), "{taken:?}");
    assert_eq!(std::fs::read(&file).unwrap(), original, "put back as it was before Cursio changed it, mark and all");
    assert!(!backup.exists(), "the copy that Cursio made is gone");
    let _ = std::fs::remove_dir_all(&home);
}

/// A file that is marked read only is refused its new place at once on Windows (`os_fs::rename_over`), after the copy of it was made: that copy is of a change that was not made, and
/// nothing names it, reads it or takes it away, so it is not left beside the file. The next change, when the file can be written, keeps the copy that a first change keeps.
#[cfg(windows)]
#[test]
fn a_copy_that_a_refused_write_made_is_taken_away_and_the_next_change_keeps_its_own() {
    let (home, folders, library) = fixture("refused");
    let file = folders.cursor.join("mcp.json");
    let backup = folders.cursor.join("mcp.json.cursio-backup");
    let original = "{\r\n  \"theme\": \"dark\",\r\n  \"mcpServers\": {}\r\n}\r\n";
    std::fs::write(&file, original).unwrap();
    crate::os_fs::set_mode(&file, 0o444).unwrap();

    let (done, _) = put(&library, &folders, "docs");
    crate::os_fs::set_mode(&file, 0o644).unwrap();
    assert!(done.iter().all(|line| line.bad), "{done:?}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), original, "the file is as it was");
    assert!(!backup.exists(), "a copy of a change that was not made is not left beside the file");
    assert!(!library.ledger_file().exists(), "and the ledger has nothing of the change that did not happen");
    assert_eq!(names_in(&folders.cursor), ["mcp.json"]);

    let (done, _) = put(&library, &folders, "docs");
    assert!(done.iter().all(|line| !line.bad), "{done:?}");
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), original, "the file as it was, kept by the change that went through");
    let taken = change(&library, &folders, Agent::Cursor, &["docs".to_string()], true, false);
    assert!(taken.iter().all(|line| !line.bad), "{taken:?}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), original, "put back as it was");
    assert!(!backup.exists(), "the copy that Cursio made is gone with the last server of its own");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_file_that_is_not_there_has_no_copy_to_wait_for() {
    let (home, folders, library) = fixture("none");
    let (done, waits) = put(&library, &folders, "docs");
    assert!(done.iter().all(|line| !line.bad), "{done:?}");
    assert_eq!(waits, 1, "a new file has no copy: the change waits for the ledger and for nothing else");
    assert_eq!(names_in(&folders.cursor), ["mcp.json"]);
    let _ = std::fs::remove_dir_all(&home);
}

#[cfg(unix)]
#[test]
fn a_copy_that_cannot_be_made_stops_the_change_says_why_and_leaves_the_file_and_the_ledger_as_they_were() {
    let (home, folders, library) = fixture("no-copy");
    let file = folders.cursor.join("mcp.json");
    let backup = folders.cursor.join("mcp.json.cursio-backup");
    let original = "{\"theme\": \"dark\"}\n";
    std::fs::write(&file, original).unwrap();
    // Where the copy goes there is a link to a place under a file: nothing can be made there, and it is not a copy that is there.
    let in_the_way = folders.cursor.join("in-the-way");
    std::fs::write(&in_the_way, "x").unwrap();
    crate::os_fs::symlink(in_the_way.join("sub").join("copy"), &backup).unwrap();

    let (done, _) = put(&library, &folders, "docs");
    assert!(done.iter().all(|line| line.bad), "{done:?}");
    let said = done.iter().map(|line| line.text.as_str()).collect::<Vec<_>>().join("\n");
    assert!(said.contains(&format!("cannot keep {} as it is: part of the path is not a folder", shown(&file))), "{said}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), original, "the file is as it was");
    assert!(!library.ledger_file().exists(), "and the ledger has nothing of the change that did not happen");
    assert_eq!(names_in(&folders.cursor), ["in-the-way", "mcp.json", "mcp.json.cursio-backup"], "no staging file or piece is left, and the link is as it was");
    assert!(std::fs::symlink_metadata(&backup).unwrap().file_type().is_symlink());
    let _ = std::fs::remove_dir_all(&home);
}
