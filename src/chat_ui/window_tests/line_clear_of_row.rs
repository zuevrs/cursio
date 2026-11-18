//! The row that comes at the end of a Thread at work, and the line that stands under it (`fix83_live_line_overlap`, backlog b204, found by
//! `fix81_chat_follow_glide`). The line (`design18_thread_alive`) is the last thing in the Thread. A row that comes is laid out whole, at its own
//! height, in the frame it comes in, and goes up into its place in a box that grows from nothing (`glide`): for the first frames its text hangs
//! below the bottom of that box, in the room where the line stands. `hang` used to hang the line under the BOX, which had not grown yet, so the
//! text of the row was drawn over the word `Working` for four frames (15, 20.5, 10.5 and 4 points at 0, 17, 33 and 50 ms). The line now hangs
//! under the row itself, inside the glide: it comes up with the row, a whole line all the way, and no frame has the two over each other. The
//! scene is the one of `follow_and_line.rs` (the line has settled, then a call comes) and the time is the window's motion clock, pinned and moved
//! by the test. The boxes are read exactly with `probe::drawn_of`: the dump of `boxes_drawn` is in whole points, and a point of rounding is more
//! than what is measured here. The same box takes a last row that GROWS (an answer that is being written). There the row keeps 24 points of its
//! own under its text, which took the first frames of the growth, so the text did not stand over the line: its last words came within 3 points of
//! the line, which stands 28 under them at rest, and went back. The second test pins that the line goes with the text at the same distance; it
//! moves the executor's clock, which the pace of the words reads (`reveal`), together with the motion clock.

use super::follow_and_line::{Boxes, began, drawn, hear, pass, thread_at_work};
use super::thought_line::ended;
use super::*;
use crate::chat::Event;
use crate::probe::drawn_of;
use std::time::Duration;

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

/// What one frame drew of the row at the end and of the line: how many points of the row's box stand over the line's box, how far under the
/// row's box the line begins (negative where it begins above its bottom), where the line stands, how much of it is seen and how high the row is.
#[derive(Clone, Copy, Debug)]
struct Seen {
    ms: u64,
    over: f32,
    gap: f32,
    line_top: f32,
    opacity: f32,
    height: f32,
}

/// The frame that is in the probe now, `ms` after the news came, for the row with the highest number among the boxes that begin with `row`
/// (`chat-tool-` for the call of the first test, `chat-said-` for the answer of the second).
fn seen(ms: u64, boxes: &Boxes, row: &str) -> Seen {
    let at = boxes.keys().filter_map(|name| name.strip_prefix(row)?.parse::<usize>().ok()).max().expect("the row is drawn");
    let (end, line) = (exact(&format!("{row}{at}")), exact("chat-live-line"));
    let opacity = drawn_of("chat-live-line").map_or(0.0, |drawn| drawn.4);
    Seen { ms, over: overlap(end, line), gap: line.1 - (end.1 + end.3), line_top: line.1, opacity, height: end.3 }
}

/// What each frame drew, one to a line, for the message of a failed check.
fn table(frames: &[Seen]) -> String {
    frames.iter().map(|s| format!("{} ms: over {:.2}, gap {:.2}, line at {:.2}, seen {:.2}, row {:.1} high", s.ms, s.over, s.gap, s.line_top, s.opacity, s.height)).collect::<Vec<_>>().join("; ")
}

#[gpui_kit::test]
fn a_row_that_comes_when_the_line_has_settled_never_stands_over_it_and_the_line_comes_up_with_the_row(cx: &mut TestAppContext) {
    // MENDED to the new fact of b2032 (say it once): a call that is at work has the row that says the work and the line goes in the frame the row comes
    // (`say_it_once.rs`), so the row that comes over a line that stays is a call that comes already over; the pins are as they were.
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

    let mut frames = vec![seen(0, &hear(cx, handle, &terminal, &view, vec![began("t1", "cargo test", "execute"), ended("t1", "cargo test")]), "chat-tool-")];
    let mut gone = 0;
    for ms in MOMENTS {
        pass(ms - gone);
        gone = ms;
        frames.push(seen(ms, &drawn(cx, handle, &view), "chat-tool-"));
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

/// One frame of a window at 60 Hz: the executor's clock, which the pace of an answer that is being written reads (`reveal`), and the motion clock,
/// which the glide and the line read, go on by 17 ms together, and the frame is drawn.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.executor().advance_clock(Duration::from_millis(17));
    cx.run_until_parked();
    pass(17);
    drawn(cx, handle, view)
}

#[gpui_kit::test]
fn an_answer_that_grows_while_the_line_stands_under_it_takes_the_line_down_with_its_last_words_at_the_same_distance(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(12));
    effort_card_frames::bring_to_front(cx, handle);
    drawn(cx, handle, &view);
    pass(300);
    drawn(cx, handle, &view);
    // The first words of the answer come and the Thread settles under them. MENDED to the new fact (b2493, his A987a «Writing нет»): the line is silent under the agent's own text
    // (it said `Writing` and stood under it), so for the line to stand under an answer that grows, the press of a Stop makes it speak (`Stopping the agent`, from the frame of the press
    // on, and the answer goes on while the agent is on its way out): then it stands under the answer and nothing moves any more.
    hear(cx, handle, &terminal, &view, vec![Event::Said { text: "The first paragraph of the answer.".into(), fresh: true }]);
    for _ in 0..40 {
        frame(cx, handle, &view);
    }
    pass(500);
    assert!(!drawn(cx, handle, &view).contains_key("chat-live-line"), "the text says the work, so no line stands under the answer that is being written");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.stop_for_test(cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    for _ in 0..40 {
        frame(cx, handle, &view);
    }
    pass(500);
    let settled = drawn(cx, handle, &view);
    assert!(settled.contains_key("chat-live-line"), "the line stands under the answer that is being written once a Stop is pressed");
    let rest = seen(0, &settled, "chat-said-");
    assert!(rest.gap >= 0.0 && rest.over <= 0.01, "at rest the line is under the answer, not over it: {rest:?}");

    // A second paragraph comes: the answer grows by a gap and a line or two, at the pace of its words, and the end of the Thread glides to the new
    // height. Before the mend the line stood still: its distance from the last words went from 28 points to 3 and back to 28 with every step.
    let words = "\n\nThe second paragraph is a line or two long, and it comes after the first one while the line stays where it is.";
    let mut frames = vec![seen(0, &hear(cx, handle, &terminal, &view, vec![Event::Said { text: words.into(), fresh: false }]), "chat-said-")];
    for step in 1..=60 {
        frames.push(seen(step * 17, &frame(cx, handle, &view), "chat-said-"));
    }
    let end = *frames.last().expect("frames were drawn");
    assert!(end.height - rest.height >= 20.0, "the answer grew by its second paragraph: {:.1} high, {:.1} before: {}", end.height, rest.height, table(&frames));
    for frame in &frames {
        assert!(frame.over <= 0.01, "{} ms: {:.1} points of the answer stand over the line: {}", frame.ms, frame.over, table(&frames));
        assert!((frame.gap - rest.gap).abs() <= 0.01, "{} ms: the line stands {:.2} under the answer and stood {:.2} under it at rest: it goes with the last words: {}", frame.ms, frame.gap, rest.gap, table(&frames));
        assert!(frame.opacity >= 0.999, "{} ms: the line stays whole while the answer grows, it does not blink: {}", frame.ms, table(&frames));
    }
}
