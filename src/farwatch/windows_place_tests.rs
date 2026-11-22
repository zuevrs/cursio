//! Where an agent of another computer works, as the rail says it (`Row::place`), when that computer is a Windows one: its folders are written as Windows writes them (`C:\Users\me\api`),
//! and the last name of one is cut at a `\` as well as at a `/`. A computer of any other kind writes a `\` as a letter of a name, and a name that has one is no two.

use super::*;

/// The place of a pane that works in `folder` and has no name of its own, as the rows of the computer say it.
fn place_of(folder: &str) -> Option<String> {
    let said = serde_json::json!([{ "pane": 1, "program": "claude", "folder": folder }]).to_string();
    let rows = parse(&said).expect("rows");
    assert_eq!(rows.len(), 1);
    let agents = agents_of("laptop", &rows, &|_| 0);
    assert_eq!(agents.len(), 1, "an agent of a known program is an agent");
    assert_eq!(agents[0].place, rows[0].place(), "the rail shows what the row says");
    rows[0].place()
}

#[test]
fn a_folder_of_a_windows_computer_is_a_place_by_its_last_name() {
    for (folder, place) in [
        (r"C:\Users\me\api", "api"),
        (r"C:\Users\me\api\", "api"),
        (r"C:\Users\me\api\\", "api"),
        ("C:/Users/me/api", "api"),
        (r"c:\work\my project", "my project"),
        (r"C:\Users", "Users"),
        (r"D:\", r"D:\"),
        ("D:/", r"D:\"),
        (r"\\box\share\team\api", "api"),
        (r"\\box\share", "share"),
    ] {
        assert_eq!(place_of(folder).as_deref(), Some(place), "{folder:?}");
    }
}

/// The ways it was said before and is said still: a Mac's or a Linux's folder is cut at a `/` and nothing else, the root is `/`, and a tab's own name wins.
#[test]
fn a_folder_of_another_kind_of_computer_is_cut_where_it_always_was() {
    for (folder, place) in [
        ("/home/me/api", "api"),
        ("/home/me/api/", "api"),
        ("/home/me/api//", "api"),
        ("/", "/"),
        ("//", "/"),
        ("/tmp", "tmp"),
        // A `\` is a letter of a name there.
        (r"/home/me/we\ird", r"we\ird"),
        (r"/srv/C:\x", r"C:\x"),
    ] {
        assert_eq!(place_of(folder).as_deref(), Some(place), "{folder:?}");
    }
    let said = serde_json::json!([{ "pane": 1, "program": "claude", "name": "billing", "folder": r"C:\Users\me\api" }]).to_string();
    assert_eq!(parse(&said).unwrap()[0].place().as_deref(), Some("billing"), "the name of the tab is what the rail says, whatever the folder is");
}

/// A folder that says nothing says no place: a row with no folder, and one with an empty one.
#[test]
fn a_row_with_no_folder_has_no_place() {
    let said = serde_json::json!([{ "pane": 1, "program": "claude" }, { "pane": 2, "program": "claude", "folder": "" }]).to_string();
    for row in parse(&said).unwrap() {
        assert_eq!(row.place(), None, "{row:?}");
    }
}
