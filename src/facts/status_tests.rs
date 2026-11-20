//! What git says of a folder is read with no panic when a word of it is not what git writes.

use super::*;

#[test]
fn a_commit_that_git_did_not_write_in_hex_is_no_cause_to_stop_reading_what_it_said() {
    // Five letters of two bytes: the seventh byte is the middle of one.
    let said = "# branch.oid \u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\n# branch.head main\n1 .M N... 100644 100644 100644 aaaa bbbb a.rs\n";
    let status = parse_status_v2(said.as_bytes());
    assert_eq!((status.branch.as_deref(), status.dirty), (Some("main"), 1), "the rest is read");
    assert_eq!(status.oid, None, "letters that are no commit are no commit");
    // What git writes is still its first letters.
    let status = parse_status_v2(b"# branch.oid 0123456789abcdef0123456789abcdef01234567\n");
    assert_eq!(status.oid.as_deref(), Some("0123456"));
}
