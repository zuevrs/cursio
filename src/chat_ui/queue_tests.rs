//! The messages that wait for their turn, in a window of GPUI's test context: each is a line over the field and no row of the
//! conversation, and its row comes when the agent takes it. No agent runs: the program of the pane is told by hand.

use super::window_tests::chat_window;
use super::*;
use crate::chat::Event;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

fn waiting(text: &str, files: &[&str]) -> Event {
    Event::User { text: text.into(), queued: true, files: files.iter().map(|file| file.to_string()).collect() }
}

/// How high the row of the item `ix` was drawn, as the last frame drew the list; `None` when it was not drawn.
fn height_of(view: &Entity<ChatView>, ix: usize, cx: &App) -> Option<f32> {
    view.read(cx).spans.borrow().span_of(ix).map(|(top, bottom)| bottom - top)
}

#[gpui_kit::test]
fn a_message_that_waits_is_drawn_once_over_the_field_and_has_its_row_when_the_agent_takes_it(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "Running turn".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Inspecting".into()), secs: 3 },
        waiting("First queued", &[]),
        waiting("Second queued", &["/tmp/a.png", "/tmp/b.txt"]),
        waiting("Third queued", &[]),
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        // Each of the three is a line over the field that offers to be said now, and has what a row of the conversation has nowhere.
        for place in 0..3 {
            assert!(all.contains(&format!("queue-send-now-{place}:")), "the line of the message at place {place} is missing in:\n{all}");
        }
        assert!(!all.contains("queue-send-now-3:"), "three lines and no more in:\n{all}");
        assert!(all.contains("msg-copy-0:"), "the message that is being answered has its row in:\n{all}");
        for ix in 1..=3 {
            assert!(!all.contains(&format!("msg-copy-{ix}:")), "the message at item {ix} waits and has no row in:\n{all}");
            assert!(!all.contains(&format!("msg-quote-{ix}:")), "nor the buttons of one in:\n{all}");
            assert_eq!(height_of(&view, ix, cx), Some(0.0), "the room of the row of item {ix}");
        }
        assert!(height_of(&view, 0, cx).is_some_and(|height| height > 20.0), "the message that went has its card");
        assert!(!view.read(cx).draft(cx).contains("queued"));

        // The agent ends the turn and takes the first of them: its row is there, in its place among the items, and the other two wait.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Done { how: chat::How::Fine, words: "done".into(), secs: 3 }, Event::Started], cx)
        });
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        {
            let log = terminal.read(cx).chat().unwrap();
            assert!(matches!(&log.items[2], Item::User { text, queued: false, .. } if text == "First queued"), "{:?}", log.items);
            assert!(matches!(&log.items[3], Item::User { queued: true, .. }) && matches!(&log.items[4], Item::User { queued: true, .. }));
        }
        assert!(all.contains("msg-copy-2:") && all.contains("msg-quote-2:"), "the message that was taken has its row, numbered as its item, in:\n{all}");
        for ix in [3, 4] {
            assert!(!all.contains(&format!("msg-copy-{ix}:")), "the item {ix} still waits in:\n{all}");
            assert_eq!(height_of(&view, ix, cx), Some(0.0), "and has no room");
        }
        assert!(height_of(&view, 2, cx).is_some_and(|height| height > 20.0), "the row that came has its card");
        assert!(all.contains("queue-send-now-1:") && !all.contains("queue-send-now-2:"), "two lines wait in the strip now in:\n{all}");
    })
    .unwrap();
}
