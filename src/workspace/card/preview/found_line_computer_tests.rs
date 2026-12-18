//! The one search's row of a line in a file, on a Computer (b2655): the file is read there, by the far end, and the line that the search found is the one that is picked once the
//! text has come, as it is on this Mac (`found_line_tests`). A path in a pane's output (`preview_open_at_line`) is a path of this Mac's disk, so in the window of a Computer it
//! opens nothing there, which is the guard that stays. The far end is a thread of this test's own, and its files are those of a folder made for the test.

use super::at_revision_tests::{described, open, settle, with};
use super::*;
use crate::far::{Far, Line};
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;
use std::time::Duration;

/// A far end in this process for the Computer `name`: what it is asked to read is read from this test's folder.
fn computer(name: &str) -> Arc<Far> {
    let place: Arc<dyn Fn() -> crate::asked::Place + std::marker::Send + Sync> = Arc::new(|| crate::asked::Place { candidates: Vec::new(), found: Default::default(), exe: PathBuf::new() });
    Far::over(
        name.to_string(),
        Duration::from_millis(50),
        Arc::new(move || {
            let (far_reads, window_writes) = std::io::pipe()?;
            let (window_reads, far_writes) = std::io::pipe()?;
            let place = place.clone();
            std::thread::spawn(move || {
                let _ = crate::far::serve_in(far_reads, far_writes, place);
            });
            Ok(Line { input: Box::new(window_writes), output: Box::new(window_reads), said: Arc::default(), hang_up: Box::new(|| {}) })
        }),
    )
}

#[gpui_kit::test]
fn the_search_of_the_text_opens_a_file_of_a_computer_at_its_line_and_a_path_of_a_pane_opens_nothing_there(cx: &mut TestAppContext) {
    // The far end runs on a thread of its own and wakes the window's task from it, which the test platform's scheduler calls "not deterministic" unless it is told that a real thread is meant to be in
    // this test.
    cx.executor().allow_parking();
    let scratch = Scratch::new("found-line-computer");
    let root = scratch.create().to_path_buf();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let lines: String = (1..=40).map(|number| format!("line {number} of the file\n")).collect();
    std::fs::write(root.join("src/lib.rs"), lines).unwrap();
    let path = root.join("src/lib.rs");

    let opened = open(cx, &root, &[]);
    with(cx, &opened, |ws, _, _| {
        ws.machine = Some("build-box".to_string());
        ws.far = Some(computer("build-box"));
    });

    // A path in a pane's output is of this Mac's disk: in the window of a Computer nothing is opened for it.
    with(cx, &opened, |ws, window, cx| ws.preview_open_at_line(&path, Some(12), window, cx));
    assert!(!described(cx, &opened).contains("preview:"), "a path of a pane's output opens nothing in the window of a Computer: {}", described(cx, &opened));

    // The row of the search is the Computer's own file: it is opened, and the line is picked when the far end's answer has come (it comes on a thread of its own).
    with(cx, &opened, |ws, window, cx| ws.preview_open_found_line(&path, 12, window, cx));
    let handle = opened.1;
    let mut text = described(cx, &opened);
    for _ in 0..200 * crate::testkit::slack() {
        if text.contains("text, 40 lines") {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        settle(cx, handle);
        text = described(cx, &opened);
    }
    assert!(text.contains("preview: src/lib.rs"), "the file of the Computer is open: {text}");
    assert!(text.contains("text, 40 lines"), "the whole file is read there: {text}");
    assert!(text.contains("preview picked: L12\n"), "the line that the search found is the one picked, on a Computer too: {text}");

    // The next row of the search, in the same file: the new line is picked.
    with(cx, &opened, |ws, window, cx| ws.preview_open_found_line(&path, 30, window, cx));
    let mut text = described(cx, &opened);
    for _ in 0..200 * crate::testkit::slack() {
        if text.contains("preview picked: L30") {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        settle(cx, handle);
        text = described(cx, &opened);
    }
    assert!(text.contains("preview picked: L30") && !text.contains("preview picked: L12\n"), "{text}");
}
