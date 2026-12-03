//! What one drop or pick of files leaves out is told (b4924): the files that had no room for the most that a message holds, and the refusals of a long drop, which are said by name for the
//! first few and counted after; and the pills that offer a refused picture's path are no more than the most a message holds.

use super::*;
use crate::chat_ui::view_offers::REFUSALS_SAID;

/// What the Thread says, as notes of the window's own, in order.
fn said(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect()
}

fn files_in(dir: &std::path::Path, count: usize, extension: &str, body: &[u8]) -> Vec<PathBuf> {
    (0..count)
        .map(|n| {
            let path = dir.join(format!("file-{n}.{extension}"));
            std::fs::write(&path, body).unwrap();
            path
        })
        .collect()
}

#[gpui_kit::test]
fn files_that_have_no_room_are_counted_in_one_line_and_the_ones_that_fit_go_along(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let dir = crate::testkit::scratch::fresh("attach-no-room");
    let dropped = files_in(&dir, MOST_FILES + 3, "txt", b"x");
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.attach(&dropped, cx));
        assert_eq!(view.read(cx).files.len(), MOST_FILES, "the most that a message holds go along");
        assert_eq!(
            said(&terminal, cx),
            [format!("3 files were not attached: {MOST_FILES} files are the most that go along with a message")],
            "the three that had no room are told in one line, and not left out without a word"
        );
        // One more that has no room is told in the singular, and a file that is attached already is not told of: it is not left out.
        view.update(cx, |view, cx| view.attach(&dropped[..=MOST_FILES], cx));
        let lines = said(&terminal, cx);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[1], format!("1 file was not attached: {MOST_FILES} files are the most that go along with a message"), "the file that stood already is not counted");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_long_drop_of_pictures_for_an_agent_that_takes_none_names_the_first_refusals_counts_the_rest_and_offers_no_more_pills_than_a_message_holds(cx: &mut TestAppContext) {
    let said_by = vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-attach-limits".into()) },
        Event::Takes { image: false },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said_by);
    let dir = crate::testkit::scratch::fresh("attach-pictures");
    let count = MOST_FILES + 4;
    let dropped = files_in(&dir, count, "png", &[0x89, b'P', b'N', b'G']);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.attach(&dropped, cx));
        assert!(view.read(cx).files.is_empty(), "the agent takes no pictures");
        assert_eq!(view.read(cx).path_offers.len(), MOST_FILES, "a pill for each picture, up to what a message holds");
        let lines = said(&terminal, cx);
        assert_eq!(lines.len(), REFUSALS_SAID + 1, "{lines:?}");
        for (n, line) in lines[..REFUSALS_SAID].iter().enumerate() {
            assert_eq!(line, &format!("Cursor Agent takes no pictures, so file-{n}.png was not attached"));
        }
        assert_eq!(lines[REFUSALS_SAID], format!("{} more files were not attached", count - REFUSALS_SAID), "the rest are counted in one line");
    })
    .unwrap();
}
