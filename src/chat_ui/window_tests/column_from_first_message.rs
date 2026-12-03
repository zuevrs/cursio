//! The column of a Thread keeps the same two edges before the first message and after it (his A1083a, 2026-11-24, on the pictures of A979k: «будто окно пока не понимает как все расположить»;
//! and his direction of 2026-12-02, b4725, on Cursor's rail). The rows, the answer and the field stepped 24 points to the right at the SECOND message, and then at the FIRST: the room that the strip of the
//! history needed at the column's left (`history_rail::gutter_for`) was taken from the words, so the window laid the column out again for it with nothing else on the move to cover the step. The strip
//! stands in the margin beside the column now and is not drawn where the margin cannot hold it (`history_rail::room_beside`), so it takes no room and nothing moves: not at the first message, not at the second.
//! Two short messages are sent through a window as a person sends them, each with a short answer, and the left edge of the first row in view and of the field is read before the first send, after the
//! first answer, 16 ms after the second send and after the second answer: the four are the same. The first message is where the Thread begins and the field glides down from the middle of the pane
//! (`newroom::slide`, up and down only), so the left edge of the field is read at every step of the glide as well: it does not move sideways.

use super::menus_and_slash::{slash_window, write_and_send};
use super::strip_narrow::{boxes, settle, size_to};
use super::*;
use crate::chat::How;
use crate::widgets;
use std::time::Duration;

/// The panes the two messages are sent in, width and height: 650 is the pane of a window of 900 beside the Sessions panel (where the pictures were taken), 700 x 450 a low window, 850 a pane
/// whose margin cannot hold the strip, 900 one that can by a little, and 1400 one that can with room to spare.
const PANES: [(f32, f32); 5] = [(650.0, 640.0), (700.0, 450.0), (850.0, 640.0), (900.0, 640.0), (1400.0, 640.0)];

/// The times, in ms after the frame of the first message, at which the field is looked at while it glides down.
const TIMES: [u64; 10] = [0, 8, 24, 40, 70, 100, 150, 199, 200, 400];

/// Within this many points two left edges are one: the library puts what it draws on a whole point and the layout is not measured to the last bit.
const SAME: f32 = 0.5;

/// The left edge of the first message in view and of the field, as the last frames drew them.
#[derive(Clone, Copy, Debug)]
struct Left {
    row: f32,
    field: f32,
}

/// A message of the person as the field sends it, and as the window hears it come back with the start of the agent's work.
fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        write_and_send(view, text, window, cx);
        let said = [Event::User { text: text.into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }];
        terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
}

/// A short answer and the end of the turn.
fn answer(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, _, cx| {
        let said = [Event::Said { text: text.into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }];
        terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
}

/// The clock of the motion goes on by `ms`, and the window is drawn until what it measures has settled (no time goes by on the clock while it is).
fn after(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    widgets::advance_clock(Duration::from_millis(ms));
    settle(cx, handle);
}

/// The left edge of the field as the last frames drew it.
fn field_left(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    let drawn = boxes(cx, handle);
    drawn.get("chat-field").unwrap_or_else(|| panic!("the field is drawn: {:?}", drawn.keys().collect::<Vec<_>>())).0
}

/// The left edge of the topmost message in view (the name of its box is `msg-box-` and its number) and of the field, as the last frames drew them.
fn left_edges(cx: &mut TestAppContext, handle: AnyWindowHandle, when: &str) -> Left {
    let drawn = boxes(cx, handle);
    let row = drawn
        .iter()
        .filter(|(name, _)| name.strip_prefix("msg-box-").is_some_and(|number| number.parse::<usize>().is_ok()))
        .min_by(|a, b| a.1 .1.total_cmp(&b.1 .1))
        .map(|(_, square)| square.0)
        .unwrap_or_else(|| panic!("{when}: a message of the person is in view: {:?}", drawn.keys().collect::<Vec<_>>()));
    let field = drawn.get("chat-field").unwrap_or_else(|| panic!("{when}: the field is drawn: {:?}", drawn.keys().collect::<Vec<_>>())).0;
    Left { row, field }
}

/// One frame of the window, `ms` of the clock of the motion after the last, and the left edge of the field in it: the frames of a move are drawn one at a time here, as a window draws them,
/// and not in one update, so that what a frame asks of the next (the Thread laying its rows out again) is done between the two.
fn field_in_a_frame(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ms: u64) -> f32 {
    cx.update_window(handle, |_, window, cx| {
        widgets::advance_clock(Duration::from_millis(ms));
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        let (x, ..) = crate::probe::drawn_of("chat-field").unwrap_or_else(|| panic!("the field is drawn: {}", crate::probe::all()));
        x
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_column_stands_where_it_will_stand_from_the_first_message_and_the_second_message_moves_nothing(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    for (width, height) in PANES {
        let hello = Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
        let (_guard, handle, terminal, view) = slash_window(cx, vec![hello]);
        size_to(cx, handle, width, height);
        let room = field_left(cx, handle);

        // The first message: the field glides down from the middle, and the answer comes after the glide, to a Thread that is at rest.
        send(cx, handle, &terminal, &view, "Short one: say one short thing.");
        let mut at = 0;
        let glide: Vec<(u64, f32)> = TIMES
            .iter()
            .map(|&time| {
                let x = field_in_a_frame(cx, handle, &view, time - at);
                at = time;
                (time, x)
            })
            .collect();
        after(cx, handle, 0);
        answer(cx, handle, &terminal, &view, "Short answer one.");
        after(cx, handle, 0);
        let first = left_edges(cx, handle, "after the first answer");

        // The second message, a moment after the Thread was quiet (the person reads, then writes).
        after(cx, handle, 1500);
        send(cx, handle, &terminal, &view, "Short two: say another short thing.");
        after(cx, handle, 16);
        let second = left_edges(cx, handle, "16 ms after the second send");
        after(cx, handle, 1284);
        answer(cx, handle, &terminal, &view, "Short answer two.");
        after(cx, handle, 0);
        let third = left_edges(cx, handle, "after the second answer");

        let steps: Vec<String> = glide.iter().map(|(time, x)| format!("{time} ms {x:.1}")).collect();
        eprintln!(
            "column {width} x {height}: the empty room's field at {room:.1}; first send, the field at [{}]; left edges (row, field): after the first answer ({:.1}, {:.1}), 16 ms after the second send ({:.1}, {:.1}), after the second answer ({:.1}, {:.1})",
            steps.join(", "),
            first.row,
            first.field,
            second.row,
            second.field,
            third.row,
            third.field,
        );
        let said = format!("{width} x {height}: after the first answer {first:?}, 16 ms after the second send {second:?}, after the second answer {third:?}");
        // The first message moves nothing sideways: the empty room's field, the field at every step of its glide down and the field of the Thread are at one left edge.
        assert!((first.field - room).abs() <= SAME, "the first message moves the column: the empty room's field is at {room}, and {said}");
        for (time, x) in &glide {
            assert!((x - room).abs() <= SAME, "the field glides down and not sideways: at {time} ms it is at {x}, the empty room's field at {room}: {said}");
        }
        for (when, edges) in [("after the first answer", first), ("16 ms after the second send", second), ("after the second answer", third)] {
            assert!((edges.row - edges.field).abs() <= SAME, "{when}: the first row and the field are at one left edge: {said}");
        }
        assert!((second.field - first.field).abs() <= SAME, "the second message moves the column: {said}");
        assert!((third.field - first.field).abs() <= SAME, "the second answer moves the column: {said}");
        assert!((second.row - first.row).abs() <= SAME && (third.row - first.row).abs() <= SAME, "the rows are where the column is: {said}");
    }
}
