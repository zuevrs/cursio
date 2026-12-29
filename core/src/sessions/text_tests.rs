//! The first lines of a session file that a Windows program wrote or edited: lines that end with CR LF, and a first line that has the
//! byte-order mark of UTF-8 in front of it.

use super::*;
use crate::testkit::scratch::Scratch;

/// The lines of `bytes`, saved as a file, that `head_lines` gives and that are JSON.
fn json_lines(name: &str, bytes: &[u8]) -> Vec<serde_json::Value> {
    let root = Scratch::new(name);
    root.create();
    let file = root.join("session.jsonl");
    std::fs::write(&file, bytes).unwrap();
    head_lines(&file, 64 * 1024).unwrap().iter().filter_map(|line| serde_json::from_str(line).ok()).collect()
}

const LINES: [&str; 3] = [
    r#"{"type":"user","cwd":"/work/proj","message":{"role":"user","content":"Fix the build"}}"#,
    r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"On it."}]}}"#,
    r#"{"type":"user","message":{"role":"user","content":"And run the tests"}}"#,
];

#[test]
fn the_lines_of_a_file_with_cr_lf_line_ends_are_each_read() {
    let lines = json_lines("sessions-crlf", format!("{}\r\n", LINES.join("\r\n")).as_bytes());
    assert_eq!(lines.len(), 3, "a line that ends with CR LF is a line");
    assert_eq!(lines[0]["cwd"], "/work/proj");
    assert_eq!(lines[2]["message"]["content"], "And run the tests");
}

#[cfg(windows)]
#[test]
fn the_first_line_of_a_file_with_a_mark_in_front_is_read_and_is_not_lost() {
    let mut bytes = b"\xEF\xBB\xBF".to_vec();
    bytes.extend(format!("{}\r\n", LINES.join("\r\n")).as_bytes());
    let lines = json_lines("sessions-mark", &bytes);
    assert_eq!(lines.len(), 3, "the first line is the one with the folder of the session");
    assert_eq!(lines[0]["cwd"], "/work/proj");
}
