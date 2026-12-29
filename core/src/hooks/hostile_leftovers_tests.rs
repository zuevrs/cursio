//! A hook report that begins with the mark of a UTF-8 file (b1592): a program of Windows writes the mark in front of what it writes, and a report that
//! begins with it is no JSON, so the whole of it was thrown away (`hostile_more_tests`, the cell of the mark). The readers of the other files drop
//! the mark (`os_fs::without_mark`, which is a Windows' alone: a Unix leaves the text as it is), and so does the reader of a report.

use super::*;
use std::io::Cursor;

const REPORT: &str = r#"{"hook_event_name":"UserPromptSubmit","session_id":"s","cwd":"/w/app","prompt":"Fix the build"}"#;

fn read(bytes: &[u8]) -> String {
    read_report(Cursor::new(bytes.to_vec()))
}

#[test]
fn a_report_that_begins_with_the_mark_of_a_utf8_file_is_read_where_the_system_writes_one() {
    let marked = read(&[b"\xEF\xBB\xBF".as_slice(), REPORT.as_bytes()].concat());
    if cfg!(windows) {
        assert_eq!(marked, REPORT, "the mark is dropped, and the report is what it said");
        assert!(serde_json::from_str::<serde_json::Value>(&marked).is_ok());
    } else {
        assert!(marked.starts_with('\u{feff}'), "a Unix leaves the text as it is");
        assert!(serde_json::from_str::<serde_json::Value>(&marked).is_err());
    }
}

#[test]
fn only_a_mark_at_the_very_start_is_dropped_and_a_report_with_none_is_read_as_it_was() {
    assert_eq!(read(REPORT.as_bytes()), REPORT);
    let inside = read(&[REPORT.as_bytes(), b"\xEF\xBB\xBF"].concat());
    assert!(inside.ends_with('\u{feff}'), "a mark that is not at the start is left where it is");
    // Two marks: the first is dropped where the system drops one, and what is after it is not looked at again.
    let twice = read(&[b"\xEF\xBB\xBF\xEF\xBB\xBF".as_slice(), REPORT.as_bytes()].concat());
    assert!(twice.starts_with('\u{feff}'), "one mark is dropped, not every mark");
    assert_eq!(read(b""), "");
    assert_eq!(read(b"\xEF\xBB\xBF"), if cfg!(windows) { "" } else { "\u{feff}" });
}
