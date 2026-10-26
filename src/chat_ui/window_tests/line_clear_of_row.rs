//! The row that comes at the end of a Thread at work, and the line that stands under it (`fix83_live_line_overlap`, backlog b204, found by
//! `fix81_chat_follow_glide`). The line (`design18_thread_alive`) is the last thing in the Thread. A row that comes is laid out whole, at its own
//! height, in the frame it comes in, and goes up into its place in a box that grows from nothing (`glide`): for the first frames its text hangs
//! below the bottom of that box, in the room where the line stands. `hang` used to hang the line under the BOX, which had not grown yet, so the text
//! of the row was drawn over the word `Working` for about three frames. The line now hangs under the row itself, inside the glide: it comes up
//! with the row, a whole line all the way, and no frame has the two over each other. The scene is the one of `follow_and_line.rs` (the line has
//! settled, then a call comes) and the time is the window's motion clock, pinned and moved by the test. The boxes are read exactly with
//! `probe::drawn_of`: the dump of `boxes_drawn` is in whole points, and a point of rounding is more than what is measured here.

use super::follow_and_line::{Boxes, began, drawn, hear, pass, thread_at_work};
use super::*;
use crate::probe::drawn_of;

/// The moments after the frame in which the call came that a frame is read at: one every 17 ms, as a window of 60 Hz draws them, until the
/// glide of the row (120 ms, `Tempo::FOLLOW_LONG`) is over, and one more at rest.
const MOMENTS: [u64; 9] = [17, 33, 50, 67, 83, 100, 117, 133, 200];

/// What the last frame drew for `name`: left, top, width, height, to the last bit.
fn exact(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = drawn_of(name).unwrap_or_else(|| panic!("{name} was not drawn"));
    (x, y, w, h)
}

/// How many points of height two boxes have in common where they also share some width (boxes that only touch have none).
fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> f32 {
    let wide = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
    let high = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
    if wide > 0.0 && high > 0.0 { high } else { 0.0 }
}

/// What one frame drew of the row that came and of the line: how many points of the row's box stand over the line's box, how far under the
/// row's box the line begins (negative where it begins above its bottom), where the line stands, and how much of it is seen.
#[derive(Clone, Copy, Debug)]
struct Seen {
    ms: u64,
    over: f32,
    gap: f32,
    line_top: f32,
    opacity: f32,
}

/// The frame that is in the probe now, `ms` after the call came, for the tool row with the highest number (the call of the test).
fn seen(ms: u64, boxes: &Boxes) -> Seen {
    let at = boxes.keys().filter_map(|name| name.strip_prefix("chat-tool-")?.parse::<usize>().ok()).max().expect("the tool row is drawn");
    let (row, line) = (exact(&format!("chat-tool-{at}")), exact("chat-live-line"));
    let opacity = drawn_of("chat-live-line").map_or(0.0, |drawn| drawn.4);
    Seen { ms, over: overlap(row, line), gap: line.1 - (row.1 + row.3), line_top: line.1, opacity }
}

/// What each frame drew, one to a line, for the message of a failed check.
fn table(frames: &[Seen]) -> String {
    frames.iter().map(|s| format!("{} ms: over {:.2}, gap {:.2}, line at {:.2}, seen {:.2}", s.ms, s.over, s.gap, s.line_top, s.opacity)).collect::<Vec<_>>().join("; ")
}

#[gpui_kit::test]
fn a_row_that_comes_when_the_line_has_settled_never_stands_over_it_and_the_line_comes_up_with_the_row(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(12));
    effort_card_frames::bring_to_front(cx, handle);
    drawn(cx, handle, &view);
    // The line comes 300 ms after the first frame and lifts the end of this pane (560 points high, under `rest::TALL`) by its room over 200 ms:
    // let it be there, and still, before the call comes.
    pass(300);
    drawn(cx, handle, &view);
    pass(500);
    let before = drawn(cx, handle, &view);
    assert!(before.contains_key("chat-live-line"), "the line has settled before the call comes");
    let settled = exact("chat-live-line");

    let mut frames = vec![seen(0, &hear(cx, handle, &terminal, &view, vec![began("t1", "cargo test", "execute")]))];
    let mut gone = 0;
    for ms in MOMENTS {
        pass(ms - gone);
        gone = ms;
        frames.push(seen(ms, &drawn(cx, handle, &view)));
    }

    let rest = *frames.last().expect("frames were drawn");
    assert!(rest.gap >= 0.0, "at rest the line is under the row, not over it: {}", table(&frames));
    for frame in &frames {
        assert!(frame.over <= 0.01, "{} ms: {:.1} points of the row stand over the line: {}", frame.ms, frame.over, table(&frames));
    }
    for frame in &frames {
        assert!((frame.gap - rest.gap).abs() <= 0.01, "{} ms: the line stands {:.2} under the row and stands {:.2} under it at rest: it comes up with the row: {}", frame.ms, frame.gap, rest.gap, table(&frames));
        assert!(frame.opacity >= 0.999, "{} ms: the line stays whole while the row comes, it does not blink: {}", frame.ms, table(&frames));
    }
    assert!((rest.line_top - settled.1).abs() <= 0.5, "the line is where it stood before the call came, {:.2}: {}", settled.1, table(&frames));
}
