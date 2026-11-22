//! A file of known bad versions that a Windows editor saved with the mark of its encoding in front (`parse`, `kept_in`): the three bytes of the mark are no part of what the file
//! says. A body that the ask got with it is kept as it came (`refresh` keeps the bytes it was given), and the copy is read again by `kept_in` at each start.

use super::*;
use crate::testkit::scratch::Scratch;

const MARK: &[u8] = b"\xEF\xBB\xBF";

const ONE_ROW: &str = r#"{"known_bad": [{"agent": "omp", "from": "14.9.0", "before": "14.9.3"}]}"#;

fn with_mark(text: &str) -> Vec<u8> {
    [MARK, text.as_bytes()].concat()
}

#[test]
fn a_file_with_the_mark_of_a_windows_editor_in_front_is_read_as_the_file_it_is() {
    let rows = parse(&with_mark(ONE_ROW)).expect("the mark is no part of the file");
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].agent, rows[0].from.as_str(), rows[0].before.as_str()), (VendorId::Omp, "14.9.0", "14.9.3"));
    // The ends of the lines of that system do not matter either.
    let crlf = ONE_ROW.replace(", ", ",\r\n");
    assert_eq!(parse(&with_mark(&crlf)).map(|rows| rows.len()), Some(1));
    // An empty list is still a file that says that nothing is known to be bad.
    assert_eq!(parse(&with_mark(r#"{"known_bad": []}"#)), Some(Vec::new()));
}

#[test]
fn the_mark_alone_and_a_mark_that_is_not_in_front_are_no_file() {
    assert_eq!(parse(MARK), None, "a mark and no text");
    assert_eq!(parse(&[ONE_ROW.as_bytes(), MARK].concat()), None, "a mark behind the text is no mark");
    assert_eq!(parse(&[MARK, MARK, ONE_ROW.as_bytes()].concat()), None, "one mark is taken off and not two");
}

#[test]
fn the_copy_that_was_kept_with_the_mark_is_read_as_it_was_kept() {
    let scratch = Scratch::new("known-bad-file-mark");
    let dir = scratch.create().to_path_buf();
    std::fs::write(dir.join(FILE), with_mark(ONE_ROW)).unwrap();
    assert_eq!(kept_in(&dir).len(), 1);
}
