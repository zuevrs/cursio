//! `checkpoint diff --json --patch` gives each change its text. A text that git did not give fails the diff, as it does without `--json`: an empty one was put in its
//! place, and it said that the change had nothing to show.

use super::*;

fn modified(path: &str) -> FileChange {
    FileChange { path: path.into(), from: None, kind: ChangeKind::Modified, old: None, new: None, utf8: true }
}

#[test]
fn a_text_that_could_not_be_had_fails_the_diff_and_is_not_an_empty_one() {
    let changes = [modified("a.txt"), modified("b.txt")];
    let failed = changes_json(&changes, true, |change| {
        if change.path == "b.txt" { Err(Error::Missing("git did not answer".to_string())) } else { Ok("text".to_string()) }
    });
    assert_eq!(failed, Err(Error::Missing("git did not answer".to_string())));
}

#[test]
fn the_texts_are_given_when_they_are_asked_for_and_not_when_they_are_not() {
    let changes = [modified("a.txt")];
    let with = changes_json(&changes, true, |_| Ok("@@ text".to_string())).unwrap();
    assert_eq!(with[0]["patch"], "@@ text");
    let without = changes_json(&changes, false, |_| panic!("a text that nobody asked for")).unwrap();
    assert!(without[0].get("patch").is_none(), "{:?}", without[0]);
}
