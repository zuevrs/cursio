//! What `cursio app-server` says on Windows, where it ends with 3 and starts nothing: one line, and it is what is so. The line said that the shared Codex
//! server "listens at a Unix address that no program can connect to there", and that is not so: Windows has such sockets, and the Codex of Windows keeps its
//! server's socket in `%CODEX_HOME%\app-server-control`. The line after it said that this relay "opens it as a Unix does and was not tried against that
//! server". A server was run (the Codex that is carried, a private home, no model turn) and it was tried: Codex's own `app-server proxy --sock` went to the
//! server's file and was answered (`101 Switching Protocols`), and what the relay does wrong is its own: on Windows it looks at no place, and the connection that
//! it would open (`os_socket`: a port and a key) reads the file at the address as a key file, which the system refuses for the file of Codex's server (error 1920).

use crate::doctor::windows::NOT_YET;

#[test]
fn the_line_that_the_doctor_lists_for_app_server_says_what_is_so_in_one_line() {
    let row = NOT_YET.iter().find(|row| row.verb == Some("app-server")).expect("the doctor lists `cursio app-server`");
    assert!(row.says.starts_with("not on Windows yet: ") && !row.says.contains('\n'), "{}", row.says);
    assert!(!row.says.contains("no program can connect"), "the line says what is not so: {}", row.says);
    // What is so: where Codex's own server keeps its socket on Windows, and whose the Unix way of opening it is.
    assert!(row.says.contains("%CODEX_HOME%") && row.says.contains("app-server-control"), "{}", row.says);
    // The word `socket` is one that only the code knows (`words_insiders_tests`, fix125), so the line says a local connection of the Unix kind.
    assert!(row.says.contains("Unix-style local connection"), "{}", row.says);
    // What was seen when a Codex server was run: Codex's own program connects to it. What the relay does wrong: it looks at no place, and its connection is Cursio's own.
    assert!(row.says.contains("`app-server proxy` connects to it"), "{}", row.says);
    assert!(row.says.contains("looks at no place for it there"), "{}", row.says);
    assert!(row.says.contains("Cursio's own (a port and a key in a file), which cannot read Codex's"), "{}", row.says);
    assert!(!row.says.contains("not tried"), "a server was run and it was tried: {}", row.says);
}

#[test]
fn the_command_ends_with_the_same_reason_as_the_doctor_in_one_line_and_the_others_keep_their_line() {
    let line = crate::windows_refusal("app-server");
    assert_eq!(line, format!("cursio app-server is not available on Windows yet: {}", super::WINDOWS_WHY));
    assert!(!line.contains('\n'), "{line}");
    // One sentence in the two places that tell it.
    let row = NOT_YET.iter().find(|row| row.verb == Some("app-server")).expect("the doctor lists `cursio app-server`");
    assert_eq!(row.says.strip_prefix("not on Windows yet: "), Some(super::WINDOWS_WHY));
    assert_eq!(row.says, super::WINDOWS_SAYS);
    // The verbs that were refused before keep what they said (the browser's own words are not in this table any more).
    assert_eq!(crate::windows_refusal("screen"), "cursio screen is not available on Windows yet");
    assert_eq!(crate::windows_refusal("--voice"), "cursio --voice is not available on Windows yet");
}
