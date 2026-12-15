//! The editors that the rows of the search stand for are asked of the disk for no longer than a blink: a walk that is out holds the list no more, no second one is begun over it, and the editors that
//! the last walk found are the ones that stand until the next one has come back.

use super::*;
use crate::editor::{Editor, Found};
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

fn has(editor: Editor) -> Found {
    Found { editor, launcher: std::path::PathBuf::from("/usr/bin/true") }
}

/// One test says all of it in the order it happens, since what a walk found is kept for the whole program and the place that a walk is asked under is one.
#[test]
fn a_walk_that_is_out_holds_the_list_no_more_and_the_editors_found_before_stand() {
    assert_eq!(editors_by(|| vec![has(Editor::Zed)]), vec![has(Editor::Zed)], "a walk that answers is the list's editors");
    // The next walk does not come back: the question stands out for the disk.
    let place = crate::stuck_disk::place_of("editors", std::path::Path::new("/"));
    let release = hold_out(&place);
    let walked = Arc::new(AtomicBool::new(false));
    let began = Instant::now();
    let told = editors_by({
        let walked = walked.clone();
        move || {
            walked.store(true, Ordering::SeqCst);
            vec![has(Editor::Cursor)]
        }
    });
    assert_eq!(told, vec![has(Editor::Zed)], "the editors of the walk that ended are the ones that stand");
    assert!(!walked.load(Ordering::SeqCst), "a second walk was begun over the one that is out");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the list was held by a disk that does not answer");
    // It comes back, and the next walk is asked again.
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(editors_by(|| vec![has(Editor::Cursor)]), vec![has(Editor::Cursor)], "a disk that answers again is asked again");
}
