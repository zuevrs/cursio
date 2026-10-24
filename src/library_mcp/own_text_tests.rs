//! The copy that the Library keeps beside an agent's file (`.cursio-backup`) is the file as the PERSON had it before Cursio first changed
//! it, so it is made at that first change of a file that is there, and at no other (b112). A file that Cursio made has none (there was
//! nothing of the person's), and its SECOND change found the file there and no copy, and made one of Cursio's own first text: a copy
//! that the dry run never named (`Plan::touches`), that the ledger did not know (`backup_ours` is false), that no put-back reads (a
//! file that Cursio made is taken away, and only it) and no take-away removed, and that held the token of the first change for good,
//! beside a file that was gone. Every file is in a folder of the test's own.

use super::*;

const TOKEN: &str = "sk-live-own-text-0123456789";

/// A throwaway home with a Cursor folder and a library of two servers, the one that is reached with a token in its headers.
fn fixture(name: &str) -> (PathBuf, Folders, Library) {
    let home = std::env::temp_dir().join(format!("cursio-library-own-text-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cursor")).unwrap();
    // Spelled the way the files are found, so that paths can be compared (a temp folder is a link on a Mac).
    let home = home.canonicalize().unwrap();
    let library = Library::at(home.join("lib"));
    library.add_server(Server::stdio("docs", "npx", &["-y", "docs-server"]), false).unwrap();
    let mut wiki = Server::remote("wiki", "https://wiki.example.com/mcp");
    wiki.headers.insert("Authorization".to_string(), format!("Bearer {TOKEN}"));
    library.add_server(wiki, false).unwrap();
    (home.clone(), Folders::under(&home), library)
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// Gives the servers to Cursor (or takes them out), and says what went wrong if anything did.
fn change_of(library: &Library, folders: &Folders, servers: &[&str], remove: bool) {
    let names: Vec<String> = servers.iter().map(|name| name.to_string()).collect();
    let done = change(library, folders, Agent::Cursor, &names, remove, false);
    assert!(done.iter().all(|line| !line.bad), "{done:?}");
}

#[test]
fn a_second_change_of_a_file_that_cursio_made_keeps_no_copy_of_cursios_own_text() {
    let (home, folders, library) = fixture("second");
    let file = folders.cursor.join("mcp.json");
    change_of(&library, &folders, &["wiki"], false);
    assert_eq!(names_in(&folders.cursor), ["mcp.json"], "a file that was not there has no copy to keep");

    // The dry run names the agent's file and the ledger, and a run writes those and nothing else.
    let plan = servers_plan(&library, &folders, Agent::Cursor, &["docs".to_string()], false).unwrap();
    assert_eq!(plan.touches(), [file, library.ledger_file()]);
    apply(&library, &plan);
    assert_eq!(names_in(&folders.cursor), ["mcp.json"], "the file as Cursio wrote it is Cursio's own text, and a copy of it is nobody's");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn taking_the_servers_out_of_a_file_that_cursio_made_leaves_nothing_beside_it_and_no_token() {
    let (home, folders, library) = fixture("gone");
    // The server with the token goes in first, so that the file that the second change finds has it.
    change_of(&library, &folders, &["wiki"], false);
    change_of(&library, &folders, &["docs"], false);
    assert!(read(&folders.cursor.join("mcp.json")).contains(TOKEN));

    change_of(&library, &folders, &["wiki", "docs"], true);
    assert!(!folders.cursor.join("mcp.json").exists(), "a file that Cursio made is taken away with the last of its entries");
    assert!(!library.ledger_file().exists(), "and the ledger has nothing left in it");
    let left = names_in(&folders.cursor);
    let with_the_token: Vec<&String> = left.iter().filter(|name| read(&folders.cursor.join(name)).contains(TOKEN)).collect();
    assert!(left.is_empty(), "nothing is left of the file in the agent's folder: {left:?}, and of those {with_the_token:?} hold the token");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn what_the_person_adds_to_a_file_that_cursio_made_stays_in_it_and_the_next_change_keeps_no_copy() {
    let (home, folders, library) = fixture("added");
    let file = folders.cursor.join("mcp.json");
    change_of(&library, &folders, &["docs"], false);
    // The person (or the agent) writes the file again with a server of their own in it.
    let mut now: Value = serde_json::from_str(&read(&file)).unwrap();
    now["mcpServers"]["mine"] = json!({ "command": "mine" });
    std::fs::write(&file, serde_json::to_string_pretty(&now).unwrap()).unwrap();

    change_of(&library, &folders, &["wiki"], false);
    let after: Value = serde_json::from_str(&read(&file)).unwrap();
    for name in ["mine", "docs", "wiki"] {
        assert!(after["mcpServers"][name].is_object(), "{name} is in the file: {after}");
    }
    // It is the ledger that says what is Cursio's: a file that it made has no first change to keep a copy of, whoever wrote in it since.
    assert_eq!(names_in(&folders.cursor), ["mcp.json"]);
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_file_that_was_the_persons_keeps_the_copy_of_its_first_change_through_the_later_ones_and_goes_back_from_it() {
    let (home, folders, library) = fixture("theirs");
    let (file, backup) = (folders.cursor.join("mcp.json"), folders.cursor.join("mcp.json.cursio-backup"));
    let original = "{\"mcpServers\":{\"mine\":{\"command\":\"mine\"}},\n \"theme\" :   \"dark\"}"; // odd spacing, no newline at the end
    std::fs::write(&file, original).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).unwrap();

    // The first change is the one that keeps the person's file, and the dry run says so.
    let first = servers_plan(&library, &folders, Agent::Cursor, &["docs".to_string()], false).unwrap();
    assert_eq!(first.touches(), [file.clone(), backup.clone(), library.ledger_file()]);
    apply(&library, &first);
    assert_eq!(read(&backup), original);

    // The next one names no copy and leaves the first as it is: the file as it was before Cursio changed it.
    let second = servers_plan(&library, &folders, Agent::Cursor, &["wiki".to_string()], false).unwrap();
    assert_eq!(second.touches(), [file.clone(), library.ledger_file()]);
    apply(&library, &second);
    assert_eq!(read(&backup), original, "the copy is of the person's file and not of what Cursio wrote");
    assert_eq!(names_in(&folders.cursor), ["mcp.json", "mcp.json.cursio-backup"]);

    // Taking both out puts the file back to the byte, with its mode, and takes the copy that Cursio made away.
    change_of(&library, &folders, &["docs", "wiki"], true);
    assert_eq!(read(&file), original, "to the byte");
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o640);
    assert_eq!(names_in(&folders.cursor), ["mcp.json"], "the copy that Cursio made is gone");
    assert!(!library.ledger_file().exists());
    let _ = std::fs::remove_dir_all(&home);
}
