//! What taking a server out of the library says when an agent's list of servers cannot be taken back: a list that cannot be read where Cursio put the server is said (and
//! is not said where it never did), a failure is marked and ends the command with 1 as `install` and `uninstall` do, and a fault of the library or its ledger is said once.
//! The removal goes on in each of them: the server leaves the library, and the agents whose lists can be read have it taken back. Each test has a home of its own.

use super::*;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> (PathBuf, Folders, Library) {
    let home = std::env::temp_dir().join(format!("cursio-library-remove-problem-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    for folder in [".claude", ".codex", ".cursor"] {
        std::fs::create_dir_all(home.join(folder)).unwrap();
    }
    let home = crate::os_fs::canonical(&home).unwrap();
    (home.clone(), Folders::under(&home), Library::at(home.join("lib")))
}

fn run(library: &Library, folders: &Folders, line: &str) -> (i32, String, String) {
    let mut said = Said::default();
    let code = run_with(library, folders, &crate::library::split_words(line).unwrap(), &mut said);
    (code, said.out, said.err)
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A home with the three agents' folders, and the server `docs` in the library and given to each of them.
fn given(name: &str) -> (PathBuf, Folders, Library) {
    let (home, folders, library) = fixture(name);
    for line in ["add server docs --env TOKEN=abc -- npx -y docs", "install server docs"] {
        let (code, out, err) = run(&library, &folders, line);
        assert_eq!((code, err.as_str()), (0, ""), "{line}: {out}");
    }
    (home, folders, library)
}

/// The lines of `out` that are marked as failed and name an agent's file.
fn marked_for(out: &str, agent: &str, file: &str) -> usize {
    out.lines().filter(|line| line.starts_with("! ") && line.contains(agent) && line.contains(file)).count()
}

#[test]
fn a_list_that_cannot_be_read_is_said_where_cursio_put_the_server_and_the_removal_that_goes_on_ends_with_1() {
    let (home, folders, library) = given("list-unreadable");
    // Cursor's list is now a file that is no object: the server that Cursio put in it may be in it still, and the list cannot be changed.
    let file = folders.cursor.join("mcp.json");
    put(&file, "[1, 2]");

    // Looked at first: the dry run says it, as `install --dry-run` does, and ends with 1 for it.
    let (code, out, err) = run(&library, &folders, "remove server docs --dry-run");
    assert_eq!((code, err.as_str(), marked_for(&out, "Cursor", "mcp.json")), (1, "", 1), "{out}");
    assert!(library.server("docs").is_ok(), "a look takes nothing away");

    let (code, out, err) = run(&library, &folders, "remove server docs");
    assert_eq!((code, err.as_str(), marked_for(&out, "Cursor", "mcp.json")), (1, "", 1), "{out}");
    // The removal went on: the server is out of the library and out of the agents whose lists could be read, and the list that could not is as it was.
    assert!(out.contains("removed the server docs"), "{out}");
    assert!(library.server("docs").is_err(), "the server is still in the library");
    let codex = folders.codex.join("config.toml");
    assert!(!codex.exists() || !std::fs::read_to_string(&codex).unwrap().contains("docs"), "Codex still lists the server");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "[1, 2]");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_list_that_cannot_be_read_in_an_agent_that_never_had_the_server_is_not_the_removals_to_say() {
    let (home, folders, library) = fixture("list-never-given");
    for line in ["add server docs --env TOKEN=abc -- npx -y docs", "install server docs --agent codex"] {
        let (code, out, err) = run(&library, &folders, line);
        assert_eq!((code, err.as_str()), (0, ""), "{line}: {out}");
    }
    // Cursor never had the server from Cursio, so its list, broken as it is, holds nothing of this removal's to take back.
    put(&folders.cursor.join("mcp.json"), "[1, 2]");
    for line in ["remove server docs --dry-run", "remove server docs"] {
        let (code, out, err) = run(&library, &folders, line);
        assert_eq!((code, err.as_str()), (0, ""), "{line}: {out}");
        assert!(!out.lines().any(|said| said.starts_with("! ")), "{line}: a list that is none of its business was said: {out}");
    }
    assert!(library.server("docs").is_err());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_ledger_that_cannot_be_read_is_said_once_by_a_removal_and_not_once_for_each_agent() {
    let (home, folders, library) = given("ledger-unreadable");
    put(&library.ledger_file(), "this is = not [valid");
    for line in ["remove server docs --dry-run", "remove server docs"] {
        let (code, out, err) = run(&library, &folders, line);
        assert_eq!((code, err.as_str()), (1, ""), "{line}: {out}");
        let said = out.lines().filter(|said| said.starts_with("! ") && said.contains("is not valid")).count();
        assert_eq!(said, 1, "{line}: one fault, said once and marked, and not once for each of the three agents: {out}");
    }
    assert!(library.server("docs").is_err(), "the removal goes on without what Cursio put where");
    let _ = std::fs::remove_dir_all(&home);
}
