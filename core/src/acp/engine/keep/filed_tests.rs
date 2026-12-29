//! The file of what a call printed is told right after the part of it that one event holds, and a turn that is ending keeps both behind its row: told alone and first, the file
//! would name a call whose row is not there yet.

use super::*;

#[test]
fn the_file_of_what_a_call_printed_waits_behind_the_end_of_a_turn_as_what_it_belongs_to_does() {
    let output = chat::Event::Output { id: "c1".into(), lines: Vec::new() };
    let filed = chat::Event::Filed { id: "c1".into(), name: "0123456789abcdef.out".into(), lines: 5000 };
    assert!(adds_a_row(&output));
    assert!(adds_a_row(&filed));
}
