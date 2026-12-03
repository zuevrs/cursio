//! A move of a line of the queue tells the program the line's words with its places (b4841), so that a queue that moved on the way does not make it swap two other lines.

use super::*;
use crate::chat::{Event, Input};

fn queued(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

#[gpui_kit::test]
fn a_move_of_a_queued_line_tells_the_program_the_words_of_the_line_that_moved(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-queue-words".into()) },
        Event::User { text: "Running turn".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Inspecting".into()), secs: 3 },
        queued("one"),
        queued("two"),
        queued("three"),
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, _, cx| {
        forget_told();
        view.update(cx, |view, cx| view.queue_move(2, 1, cx));
        assert_eq!(said_so(), vec![Input::QueueMove { from: 2, to: 1, text: Some("three".into()) }]);
        // The window's rows are one, three, two now: the line at the first place is still `one`.
        view.update(cx, |view, cx| view.queue_move(0, 1, cx));
        assert_eq!(said_so().last(), Some(&Input::QueueMove { from: 0, to: 1, text: Some("one".into()) }));
    })
    .unwrap();
}
