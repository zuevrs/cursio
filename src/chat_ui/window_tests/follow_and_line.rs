//! A tool row that comes at the end of a Thread at work, in a window, and what moves the rows above it (`fix81_chat_follow_glide`). The row's
//! own way (its box and the gap above it, 38 points: more than the 28 of `glide::LONG_ABOVE`) is followed on `Tempo::FOLLOW_LONG`. The line
//! at the end of the Thread (`design18_thread_alive`) keeps a room of its own: in a pane that keeps no room under its end (this one is 560 points
//! high) the end of the list is up by `ROOM` from the first frame of the turn, with the message that began it, and no move comes when the line does (MENDED to the new fact: it used to
//! lift the end over `Tempo::LEAVE` in the frame in which it came, and a row that came in that very frame went up with both moves). So the glide of a row is its own alone, whether the
//! line has settled or is just coming. This is what `chat_follow_gui.sh` reads in the app: 36.8 / 63.2 / 92.1 per cent at 17 / 33 / 67 ms is the row's own glide. The time is the window's motion clock,
//! pinned and moved by the test, so the numbers are the same in every run. The boxes the probe names are in whole points: each number that is
//! compared here is rounded, and the tolerance of 2 points is for that and for nothing else. The window is brought to front, as a script says
//! `active yes` (news that comes to a window that is behind gets the New line, 28 points more in the way of the row), and the call is a command, not
//! a file that is read (a file is offered as a chip over the field, which takes 47 points of the list at once and is not the glide).

use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::live_line::ROOM;
use crate::widgets::Tempo;
use std::collections::BTreeMap;
use std::time::Duration;

type Placed = (f32, f32, f32, f32);
pub(super) type Boxes = BTreeMap<String, Placed>;

const WIDTH: f32 = 860.0;
const HEIGHT: f32 = 560.0;
/// Three whole-point numbers are rounded in each of the sums below (where the row above was, where it is, and the way of the row), so a sum
/// can be two points away from the curve that it follows, and no more.
const ROUNDED: f32 = 2.0;
/// The moments that the rows above are read at, in milliseconds after the frame in which the row came.
const MARKS: [u64; 8] = [17, 33, 50, 67, 100, 150, 200, 300];

fn message(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A Thread at work that fills the pane, as the stand-in of the script has it: `turns` finished turns, then a question that has no answer yet,
/// so the row that comes next is a tool row right under the question.
pub(super) fn thread_at_work(turns: usize) -> Vec<Event> {
    let mut told = Vec::new();
    for n in 0..turns {
        told.push(message(&format!("question {n}")));
        told.push(Event::Started);
        told.push(Event::Said { text: format!("answer {n}\n\nthe second paragraph of answer {n}, which is a line or two long"), fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    told.push(message("the last question"));
    told.push(Event::Started);
    told.push(Event::Working { doing: None, secs: 0 });
    told
}

pub(super) fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(WIDTH), px(HEIGHT)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// What the window is told, and one frame drawn after it: the first frame of what came.
pub(super) fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// Time goes by on the window's motion clock, which the glide and the line both read.
pub(super) fn pass(ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
}

/// The box of the question that the agent is working on: the message with the highest number.
fn question(boxes: &Boxes) -> String {
    let ix = boxes.keys().filter_map(|name| name.strip_prefix("msg-box-")?.parse::<usize>().ok()).max().expect("a question is drawn");
    format!("msg-box-{ix}")
}

/// The box of the tool row: the tool with the highest number.
fn tool_row(boxes: &Boxes) -> Placed {
    let ix = boxes.keys().filter_map(|name| name.strip_prefix("chat-tool-")?.parse::<usize>().ok()).max().expect("a tool row is drawn");
    boxes[&format!("chat-tool-{ix}")]
}

/// How the row above the tool went when the call came: its top in the first frame of the tool row (0 ms) and at each of the `MARKS`, the boxes
/// of the last frame, and the way of the row, read from where everything stands at the end: its box and the gap that it has above it.
struct Track {
    tops: Vec<(u64, f32)>,
    way: f32,
    last: Boxes,
}

impl Track {
    /// The points that the rows above went up in all.
    fn total(&self) -> f32 {
        self.tops[0].1 - self.tops.last().expect("a frame was drawn").1
    }

    /// The points that the rows above had gone up `ms` after the row came.
    fn rose(&self, ms: u64) -> f32 {
        let (_, top) = self.tops.iter().find(|(at, _)| *at == ms).expect("that moment was read");
        self.tops[0].1 - top
    }
}

/// Tells the Thread of what `call` says (a call that begins, or one that comes already over) and reads the rows above its row for 300 ms of the clock. `above` is the
/// question, which stays the row above the tool.
fn track(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, above: &str, call: Vec<Event>) -> Track {
    let first = hear(cx, handle, terminal, view, call);
    let mut tops = vec![(0, first[above].1)];
    let mut gone = 0;
    let mut last = first;
    for ms in MARKS {
        pass(ms - gone);
        gone = ms;
        last = drawn(cx, handle, view);
        tops.push((ms, last[above].1));
    }
    let (tool, over) = (tool_row(&last), last[above]);
    let way = tool.3 + (tool.1 - (over.1 + over.3));
    Track { tops, way, last }
}

pub(super) fn began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

/// How far along `tempo` is when `ms` of the clock are gone.
fn along(tempo: Tempo, ms: u64) -> f32 {
    tempo.curve.at(ms as f32 / tempo.time.as_millis() as f32)
}

#[gpui_kit::test]
fn a_tool_row_that_comes_when_the_line_has_settled_is_followed_on_its_own_long_ease_out_and_the_rows_above_go_by_its_way_alone(cx: &mut TestAppContext) {
    // MENDED to the new fact of b2032 (say it once): a call that is at work has the row that says the work by its shimmer and the line goes in the frame the row comes
    // (`say_it_once.rs`), so the row that comes over a line that stays is a call that comes already over; the pins are as they were.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(12));
    effort_card_frames::bring_to_front(cx, handle);
    drawn(cx, handle, &view);
    // The line comes 300 ms after the first frame, into a room that is there since that frame: let it have come before the call comes.
    pass(300);
    drawn(cx, handle, &view);
    pass(500);
    let before = drawn(cx, handle, &view);
    let (line, above) = (before["chat-live-line"], question(&before));
    let seen = track(cx, handle, &terminal, &view, &above, vec![began("t1", "cargo test", "execute"), super::thought_line::ended("t1", "cargo test")]);
    let total = seen.total();
    assert!(total > 28.0, "the first tool row has a way of more than the 28 points of `LONG_ABOVE`, so it takes FOLLOW_LONG: {total}; {:?}", seen.tops);
    assert!((total - seen.way).abs() <= ROUNDED, "the rows above went by the row and its gap, {}, and by no room of the line: {total}; {:?}", seen.way, seen.tops);
    let long = Tempo::FOLLOW_LONG;
    for ms in MARKS {
        let (rose, expected) = (seen.rose(ms), total * along(long, ms));
        assert!((rose - expected).abs() <= ROUNDED, "{ms} ms: the rows above have gone {rose} of {total} points, the long ease-out has gone {expected:.1}: {:?}", seen.tops);
    }
    for pair in seen.tops.windows(2) {
        assert!(pair[1].1 <= pair[0].1, "the rows above only go up while the row comes: {:?}", seen.tops);
    }
    assert!((seen.last["chat-live-line"].1 - line.1).abs() <= 0.5, "the line, which rests at the end, did not move for the row: {line:?} then {:?}", seen.last["chat-live-line"]);
}

#[gpui_kit::test]
fn a_tool_row_that_comes_in_the_frame_in_which_the_line_comes_goes_by_its_own_way_alone_for_the_room_of_the_line_was_there_before(cx: &mut TestAppContext) {
    // MENDED to the new fact (the room of the line is the turn's from its first frame, `Live::lay_with`): the line lifted the end by `ROOM` when it came, a row that came in the same frame
    // went up with both moves and the track of the rows above held their sum. The end is up already when the line comes, so the rows above hold the row's own way and no more.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(12));
    effort_card_frames::bring_to_front(cx, handle);
    drawn(cx, handle, &view);
    // The frame in which the line comes, and in the same instant of the clock the call.
    pass(300);
    let came = drawn(cx, handle, &view);
    assert!(came.contains_key("chat-live-line"), "the line came in this frame");
    let above = question(&came);
    let seen = track(cx, handle, &terminal, &view, &above, vec![began("t1", "cargo test", "execute")]);
    let total = seen.total();
    assert!((total - seen.way).abs() <= ROUNDED, "the rows above went by the row, {}, and by no room of the line, {ROOM}, which was there before the line came: {total}; {:?}", seen.way, seen.tops);
    let long = Tempo::FOLLOW_LONG;
    for ms in MARKS {
        let (rose, expected) = (seen.rose(ms), seen.way * along(long, ms));
        assert!((rose - expected).abs() <= ROUNDED, "{ms} ms: the rows above have gone {rose} points, the row's own move has gone {expected:.1}: {:?}", seen.tops);
    }
    for pair in seen.tops.windows(2) {
        assert!(pair[1].1 <= pair[0].1, "the rows above only go up while the row comes: {:?}", seen.tops);
    }
}
