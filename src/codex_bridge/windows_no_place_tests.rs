//! DECIDED (b2104): the line stays. On Windows the relay's `find_socket` looks at no place, and `windows_why!` says exactly that (`windows_words_tests` pins the words; this pins the
//! thing that the words are about, so that one cannot change without the other).
//!
//! Why it is not connected: Codex's own `app-server proxy --sock` goes to the file of its server there, but to use it the relay would need (1) a look at the place that does not open the
//! file with `os_socket`, which reads it as a key file and is refused by the system for this one (error 1920); (2) a way to tell a server that listens from the file that a killed one left
//! (`app-server daemon version` says 10061 for it), which asks Codex; (3) the window's `Join a session...`, `cursio doctor` and `main`'s refusal of the verb taught the new fact; and
//! (4) all of it tried against a running Codex server, which is an agent, and no agent is run by a test. That is more than the half hour that an item of this size is given, so what is
//! said stays what is so. A change that connects on Windows breaks the test below on purpose: mend it to the new fact and the words of the line with it.

use super::*;
use crate::testkit::scratch::Scratch;

#[test]
fn the_relay_looks_at_no_place_on_windows_not_even_at_a_file_that_stands_where_codex_keeps_its_socket() {
    let scratch = Scratch::new("codex-bridge-no-place");
    let folder = scratch.create();
    let place = folder.join("app-server-control").join("app-server-control.sock");
    std::fs::create_dir_all(place.parent().unwrap()).unwrap();
    // A file of no bytes, as the file of Codex's server is there (a reparse point of no bytes): it is at a place that would be looked at, and it is not.
    std::fs::write(&place, b"").unwrap();
    let said = find_socket(&[place.clone(), folder.join("another.sock")], Duration::from_secs(1)).unwrap_err();
    assert_eq!(said, format!("the shared Codex server {NOT_ON_WINDOWS}"), "what the window's door tells by (`sessions::join::held_answer`) is the end of it");
    assert!(!said.contains(place.to_str().unwrap()), "no place is named, for none was looked at: {said}");
    // And it is what the words of the line say of it, which the doctor lists and the command ends with.
    assert!(WINDOWS_WHY.contains("looks at no place for it there"), "{WINDOWS_WHY}");
}
