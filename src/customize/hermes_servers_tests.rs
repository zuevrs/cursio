//! What the Customize view lists of Hermes's servers: the names under `mcp_servers:` of its `config.yaml`, read by the lines of the file (Cursio has no reader of YAML). A file that does not
//! read cleanly is a line in words and no name, and nothing of it is ever read as JSON. Stand-in homes, nothing of the real home, no real agent.

use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::vendors::customize::Kind;

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-customize-hermes-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn config_in(home: &Path, text: &str) -> PathBuf {
    let file = VendorId::Hermes.spec().default_home_in(home).join("config.yaml");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, text).unwrap();
    file
}

fn names(list: &Customize) -> Vec<&str> {
    list.entries[Kind::Servers.index()].iter().filter(|entry| entry.agent == Some(VendorId::Hermes)).map(|entry| entry.name.as_str()).collect()
}

#[test]
fn hermes_lists_the_names_under_its_servers_key_and_marks_cursios_own() {
    let dir = folder("names");
    let home = dir.join("home");
    let file = config_in(
        &home,
        "model:\n  default: x\nmcp_servers:\n  filesystem:\n    command: \"npx\"\n    args: [\"-y\", \"srv\", \"SECRET-ARG\"]\n  \"remote one\":\n    url: \"https://mcp.example.com/mcp\"\n    headers:\n      Authorization: \"Bearer SECRET-HEADER\"\n  cursio:\n    command: \"/x/cursio\"\n    args: [\"mcp\"]\n",
    );
    let list = read(&World::under(&home, None));
    assert_eq!(list.here, vec![VendorId::Hermes]);
    assert_eq!(names(&list), ["filesystem", "remote one", "cursio"], "the names, in the order of the file");
    let entries = &list.entries[Kind::Servers.index()];
    assert!(entries.iter().all(|entry| entry.scope == Scope::User && entry.file.as_deref() == Some(file.as_path())), "the person's own file, shown as theirs");
    assert!(entries.iter().all(|entry| entry.about.is_empty()), "names only: what starts a server is not read out");
    assert!(entries.iter().all(|entry| !entry.name.contains("SECRET") && !entry.about.contains("SECRET")), "no argument and no header is read");
    let cursio = entries.iter().find(|entry| entry.name == "cursio").unwrap();
    assert_eq!(cursio.source, Source::Cursio, "the one called `cursio` is Cursio's own");
    assert_eq!(entries.iter().find(|entry| entry.name == "filesystem").unwrap().source, Source::Own);
    assert!(list.notes.iter().all(|note| note.kind != Kind::Servers), "{:?}", list.notes);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_has_no_servers_or_is_not_there_lists_none_and_says_nothing() {
    let dir = folder("none");
    let home = dir.join("home");
    // The folder is there (so Hermes is), the file is not.
    fs::create_dir_all(VendorId::Hermes.spec().default_home_in(&home)).unwrap();
    let list = read(&World::under(&home, None));
    assert!(names(&list).is_empty() && list.notes.iter().all(|note| note.kind != Kind::Servers), "{:?}", list.notes);
    // A fresh home's file: the servers are an example in comments.
    config_in(&home, "# Hermes\nmodel:\n  default: x\n# mcp_servers:\n#   filesystem:\n#     command: npx\n");
    let list = read(&World::under(&home, None));
    assert!(names(&list).is_empty() && list.notes.iter().all(|note| note.kind != Kind::Servers), "{:?}", list.notes);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_does_not_read_cleanly_is_a_line_in_words_and_no_count_and_never_a_word_of_json() {
    let dir = folder("unclean");
    let home = dir.join("home");
    for text in ["mcp_servers: {a: {command: x}}\nmodel: y\n", "mcp_servers:\n\ta:\n\t\tcommand: x\n", "mcp_servers:\n  - a\n  - b\n"] {
        config_in(&home, text);
        let list = read(&World::under(&home, None));
        assert!(names(&list).is_empty(), "no name from a file that was not read cleanly: {text:?}");
        let note = list.notes.iter().find(|note| note.kind == Kind::Servers && note.agent == Some(VendorId::Hermes)).unwrap_or_else(|| panic!("a line in words for {text:?}: {:?}", list.notes));
        assert!(note.text.contains("config.yaml") && !note.text.to_lowercase().contains("json"), "{}", note.text);
        assert_eq!(list.rows(Kind::Servers).iter().filter(|row| row.entries.iter().any(|entry| entry.agent == Some(VendorId::Hermes))).count(), 0, "no row, so no count");
    }
    let _ = fs::remove_dir_all(&dir);
}
