//! What `forget` takes out of Codex's config when it takes out the tables that Cursio had Codex trust its hooks by: the table, and the lines of it. A
//! table was its head and every line down to the next table, so the comment that a person wrote right above the table that comes after Cursio's (it is
//! the person's, and says what that table is) went with it. Nothing that is not Cursio's is touched.

use super::*;

const HOOKS: &str = "/home/me/.codex/hooks.json";

/// Cursio's hooks as they stand in `hooks.json`, and the keys that Codex keeps them by.
fn ours() -> (Vec<Mine>, Vec<String>) {
    let hooks = mine(Path::new(HOOKS), Some(&add(None).unwrap().unwrap().0)).unwrap();
    let keys = hooks.iter().map(|one| one.key.clone()).collect();
    (hooks, keys)
}

#[test]
fn a_comment_right_above_the_table_after_cursios_is_the_persons_and_stays() {
    let (hooks, keys) = ours();
    // Cursio's tables come after what the person had, and the person wrote the next table after them, as Codex does when it is told to trust a folder.
    let told = trust(Some("model = \"o3\"\n"), &hooks).unwrap().unwrap();
    let after = "# Terminal settings\n[tui]\ntheme = \"dark\"\n";
    let left = forget(Some(&format!("{told}\n{after}")), &keys).unwrap().unwrap();
    assert_eq!(left, format!("model = \"o3\"\n\n{after}"), "the comment is the next table's: the config is what the person had");

    // The line break the person's file has is the one of what is left, with the comment and all.
    let crlf = format!("{told}\n{after}").replace('\n', "\r\n");
    let left = forget(Some(&crlf), &keys).unwrap().unwrap();
    assert_eq!(left, format!("model = \"o3\"\n\n{after}").replace('\n', "\r\n"));

    // More than one line of comment: every line that touches the table is the table's.
    let long = "# the terminal\n# is dark\n[tui]\ntheme = \"dark\"\n";
    let left = forget(Some(&format!("{told}\n{long}")), &keys).unwrap().unwrap();
    assert_eq!(left, format!("model = \"o3\"\n\n{long}"));
}

#[test]
fn a_comment_that_a_person_put_in_cursios_own_table_goes_with_it_as_before() {
    let (hooks, keys) = ours();
    let told = trust(None, &hooks).unwrap().unwrap();
    // A note under each hash, and a blank line after it before the next table: the note is in the table, and is not left behind.
    let noted = told.lines().flat_map(|line| if line.starts_with("trusted_hash") { vec![line, "# checked by hand"] } else { vec![line] }).collect::<Vec<_>>().join("\n") + "\n";
    let left = forget(Some(&noted), &keys).unwrap().unwrap();
    assert!(!left.contains('#') && !left.contains("hooks.state"), "{left:?}");
    // And with a table after them, with no comment above it.
    let left = forget(Some(&format!("{noted}\n[tui]\ntheme = \"dark\"\n")), &keys).unwrap().unwrap();
    assert!(!left.contains('#') && !left.contains("hooks.state"), "{left:?}");
    assert_eq!(left, "[tui]\ntheme = \"dark\"\n");
}
