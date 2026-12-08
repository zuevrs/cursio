//! The geometry of a Thread at work, frame by frame (`pack_thread_live_run_motion_look_1206`, the owner's A1277: «какие то скачки, наслоения, дерганная генерация текста»). The rule of
//! the zone: while an agent works nothing that is already on the screen moves except by the one glide of the list that follows its end, a new row is whole in its first frame, and a
//! reader who scrolled up is never moved. The scenes of `no_flash_scenes` (an agent told by hand, a frame every 16.7 ms, every row's box written down) are read here for what he
//! calls jumps and layers, with no detector of flashes between: only what a row's box did.
//!
//! - a way that an old row goes in the frames that follow an event is a glide: a move of 16 points or more in one frame goes on in the next frame by at least a quarter of it, and
//!   no move of 8 points or more is taken back by the next one (the dip of a row that is let in and shut at once);
//! - no row is drawn over another: a box that is at least a point tall starts below the box of the row before it in the list;
//! - a reader who has scrolled up is not moved by what the agent does at the end of the list.
//!
//! The judges are tried on the frames that they are for (a jump, a dip, a layer, a glide that is let through), so that a test that passes is not one that sees nothing.

use super::follow_and_line::began;
use super::no_flash_scenes::{PANE, Stage, long_answer};
use super::scroll_scan::{done, finished};
use super::*;
use crate::chat::Detail;
use crate::chat_ui::flash_frames::{Frame, Place, row_key};
use std::collections::BTreeMap;

/// A move of at least this many points in one frame is looked at as the start of a glide.
const BIG: f32 = 16.0;
/// What the next frame must still carry on of a big move, as a share of it: a glide that has an ease-out goes on by more than half, a jump goes on by nothing.
const GOES_ON: f32 = 0.25;
/// A move that the next frame takes back by at least this much is a dip.
const DIP: f32 = 8.0;
/// Two rows are drawn over each other by more than this (points: layout rounds to a half).
const LAYER: f32 = 1.0;

/// A row of one frame: where its box stood.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    item: usize,
    part: usize,
    top: f32,
    height: f32,
}

/// The rows that a frame drew, in the order of the list.
fn rows_of(frame: &Frame) -> Vec<Row> {
    let mut rows: Vec<Row> = frame.places.iter().filter_map(|(name, place)| row_key(name).map(|(item, part)| Row { item, part, top: place.y, height: place.h })).collect();
    rows.sort_by_key(|row| (row.item, row.part));
    rows
}

/// How far a row of the frame is drawn over the row before it in the list, the most: the bottom of the one against the top of the next. Boxes with no height are not drawn.
fn most_layered(frame: &Frame) -> f32 {
    let rows: Vec<Row> = rows_of(frame).into_iter().filter(|row| row.height >= 1.0).collect();
    rows.windows(2).map(|pair| pair[0].top + pair[0].height - pair[1].top).fold(0.0, f32::max)
}

/// How an old row went from frame to frame: its top in each frame in which it was drawn, the frames that follow `from` (the first of them is the move into it).
fn tops_of(frames: &[Frame], from: usize) -> BTreeMap<(usize, usize), Vec<(usize, f32)>> {
    let mut out: BTreeMap<(usize, usize), Vec<(usize, f32)>> = BTreeMap::new();
    for (at, frame) in frames.iter().enumerate().skip(from) {
        for row in rows_of(frame) {
            out.entry((row.item, row.part)).or_default().push((at, row.top));
        }
    }
    out
}

/// What is wrong with the way one row went (its moves, one for each frame it was in and the frame before it was too), or nothing.
fn why_not_a_glide(steps: &[f32]) -> Option<String> {
    for (at, pair) in steps.windows(2).enumerate() {
        let (now, next) = (pair[0], pair[1]);
        // A dip is a jump that the next frame takes back, and is named first.
        if now.abs() >= DIP && next.abs() >= DIP && next.signum() != now.signum() {
            return Some(format!("moved by {now:+.0} and the next frame took {next:+.0} of it back (step {at}): a dip"));
        }
        if now.abs() >= BIG && !(next.abs() >= GOES_ON * now.abs() && next.signum() == now.signum()) {
            return Some(format!("moved by {now:+.0} in one frame (step {at}) and by {next:+.0} in the next: a jump, not a glide"));
        }
    }
    None
}

/// Every old row's way through the frames from `from`, judged: what is wrong with each, with the row and the frame where it begins.
fn faults_of(frames: &[Frame], from: usize) -> Vec<String> {
    let mut faults = Vec::new();
    for ((item, part), tops) in tops_of(frames, from) {
        // The steps of one stretch of frames in which the row was drawn without a gap (a row that goes out of the list and comes back is two).
        let mut steps: Vec<f32> = Vec::new();
        let mut start = 0;
        let flush = |steps: &mut Vec<f32>, start: usize, faults: &mut Vec<String>| {
            if let Some(why) = why_not_a_glide(steps) {
                faults.push(format!("row {item}.{part} from frame {start}: {why}"));
            }
            steps.clear();
        };
        for pair in tops.windows(2) {
            let ((was, before), (at, now)) = (pair[0], pair[1]);
            if at != was + 1 {
                flush(&mut steps, start, &mut faults);
            }
            if steps.is_empty() {
                start = at;
            }
            steps.push(now - before);
        }
        flush(&mut steps, start, &mut faults);
    }
    faults
}

fn frame_of(n: u64, rows: &[(usize, usize, f32, f32)]) -> Frame {
    Frame { n, ms: n * 16, places: rows.iter().map(|&(item, part, y, h)| (format!("thread-row-{item}.{part}"), Place::at(0.0, y, 600.0, h))).collect(), ..Frame::default() }
}

/// Frames of a row that goes by `steps`, from `top`: the row under it goes with it.
fn walk(top: f32, steps: &[f32]) -> Vec<Frame> {
    let mut at = top;
    let mut frames = vec![frame_of(0, &[(1, 0, at, 40.0), (2, 0, at + 60.0, 40.0)])];
    for (n, step) in steps.iter().enumerate() {
        at += step;
        frames.push(frame_of(n as u64 + 1, &[(1, 0, at, 40.0), (2, 0, at + 60.0, 40.0)]));
    }
    frames
}

#[test]
fn a_glide_is_let_through_and_a_jump_a_dip_and_a_layer_are_not() {
    // The turn end as the measure of a stand-in's run drew it: ease-out steps, then the same move all at once, then a dip of the line that forms and goes.
    let glide = [-29.0, -41.0, -31.0, -19.0, -11.0, -6.0, -3.0, 2.0, 1.0];
    assert_eq!(faults_of(&walk(500.0, &glide), 0), Vec::<String>::new());
    let ease = [-14.0, -10.0, -6.0, -4.0, -2.0, -1.0];
    assert_eq!(faults_of(&walk(500.0, &ease), 0), Vec::<String>::new());
    let jump = [0.0, -176.0, 0.0, 0.0];
    assert_eq!(faults_of(&walk(500.0, &jump), 0).len(), 2, "both rows of the frame jumped");
    let dip = [0.0, -24.0, 24.0, 0.0];
    assert!(faults_of(&walk(500.0, &dip), 0)[0].contains("dip"));
    // The way of a row of 92 points that is shut in one frame and one that is let go over a few: the first is the jump that the plan card made.
    assert!(!faults_of(&walk(500.0, &[92.0, 0.0, 0.0]), 0).is_empty());
    assert!(faults_of(&walk(500.0, &[30.0, 20.0, 13.0, 9.0, 7.0, 4.0, 3.0, 1.0]), 0).is_empty());
    // A move that is a hair is none, and what stood before `from` is not judged.
    assert!(faults_of(&walk(500.0, &[3.0, -3.0, 4.0, -4.0]), 0).is_empty());
    assert!(faults_of(&walk(500.0, &[-176.0, 0.0]), 2).is_empty());
    // A layer: the second box starts above the bottom of the first.
    let layered = frame_of(0, &[(1, 0, 100.0, 80.0), (2, 0, 150.0, 40.0)]);
    assert!((most_layered(&layered) - 30.0).abs() < 0.01);
    let apart = frame_of(0, &[(1, 0, 100.0, 80.0), (2, 0, 180.0, 40.0), (3, 0, 224.0, 0.0), (4, 0, 224.0, 30.0)]);
    assert_eq!(most_layered(&apart), 0.0, "touching rows and a row with no height are no layer");
}

/// The steps of a plan with the first `done` of three done and the next at work.
fn plan(done: usize) -> Event {
    let status = |at: usize| if at < done { StepStatus::Done } else if at == done { StepStatus::Doing } else { StepStatus::Pending };
    Event::Plan { steps: ["Find where the timeout is read", "Read the value once", "Run the tests"].into_iter().enumerate().map(|(at, what)| Step { what: what.into(), status: status(at) }).collect() }
}

/// A turn of work as an agent does it, in the look that a person has (a run of calls is one closed line), after the message has risen to its place: words, a read, a plan, a command that runs and prints and ends, the plan that is done, and an
/// answer with a code block and a table; the frame from which the rows are judged.
fn a_turn_of_work(cx: &mut TestAppContext) -> (Stage, usize) {
    let mut stage = Stage::open_grouped(cx, finished(6), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Fix the timeout so that it is read once", false);
    // The message that is sent goes to its line (`page`): an act of the reader, and its own move.
    stage.frames(cx, 40);
    let from = stage.rec.frames.len();
    stage.tell(cx, &[Event::Working { doing: None, secs: 0 }]);
    stage.stream(cx, "I will look at where the timeout is read first, and then at the code that starts a session, because the two may not agree with each other.", 1, true);
    stage.tell(cx, &[began("r1", "Read src/client.rs", "read")]);
    stage.frames(cx, 12);
    stage.tell(cx, &[Event::ToolEnded { id: "r1".into(), title: "Read src/client.rs".into(), ok: true, details: Vec::new(), stopped: false }]);
    stage.frames(cx, 10);
    stage.tell(cx, &[plan(1)]);
    stage.frames(cx, 14);
    stage.stream(cx, "The value is read twice, so I will run the tests that open a session twice.", 2, true);
    stage.tell(cx, &[began("c1", "Run cargo test --release resume", "execute")]);
    stage.frames(cx, 30);
    let output = (1..=14).map(|n| format!("test resume::case_{n} ... ok")).collect::<Vec<_>>().join("\n");
    stage.tell(cx, &[Event::ToolEnded { id: "c1".into(), title: "Run cargo test --release resume".into(), ok: true, details: vec![Detail::Output(output)], stopped: false }]);
    stage.frames(cx, 24);
    stage.tell(cx, &[plan(3)]);
    stage.frames(cx, 30);
    stage.stream(cx, &long_answer(), 3, true);
    stage.end(cx);
    let from = from.min(stage.rec.frames.len());
    (stage, from)
}

/// The frame of `frames` from `from` on in which an old row moved the most, and the rows of it and of the frames around it, as a text for a failure to say.
fn around_the_largest_move(frames: &[Frame], from: usize) -> String {
    let mut at = from + 1;
    let mut most = 0.0f32;
    for n in from + 1..frames.len() {
        let before = rows_of(&frames[n - 1]);
        for row in rows_of(&frames[n]) {
            if let Some(was) = before.iter().find(|old| (old.item, old.part) == (row.item, row.part))
                && (row.top - was.top).abs() > most
            {
                (most, at) = ((row.top - was.top).abs(), n);
            }
        }
    }
    let mut out = format!("the largest move of an old row, {most:.0} points, is in frame {at}:");
    for (n, frame) in frames.iter().enumerate().take((at + 4).min(frames.len())).skip(at.saturating_sub(3)) {
        let rows: Vec<String> = rows_of(frame).iter().filter(|row| row.item >= 17).map(|row| format!("{}.{} {:.0}+{:.0}", row.item, row.part, row.top, row.height)).collect();
        out.push_str(&format!("\n  frame {n} ({} ms): {} [{}]", frame.ms, rows.join(" | "), frame.note.clone().unwrap_or_default()));
    }
    out
}

/// The most that any frame of `frames` drew one row over another.
fn most_layered_in(frames: &[Frame]) -> f32 {
    frames.iter().map(most_layered).fold(0.0, f32::max)
}

#[gpui_kit::test]
fn a_turn_of_work_is_glides_and_no_layers_from_the_first_word_to_the_footer(cx: &mut TestAppContext) {
    let (stage, from) = a_turn_of_work(cx);
    let frames = &stage.rec.frames;
    assert!(frames.len() - from > 300, "the scene drew {} frames", frames.len() - from);
    assert!(most_layered_in(&frames[from..]) <= LAYER, "a row was drawn over another by {} points", most_layered_in(&frames[from..]));
    let faults = faults_of(frames, from);
    assert!(
        faults.is_empty(),
        "{} moves of old rows that are no glide:\n{}\n{}",
        faults.len(),
        faults.iter().take(12).cloned().collect::<Vec<_>>().join("\n"),
        around_the_largest_move(frames, from)
    );
}

#[gpui_kit::test]
fn calls_that_begin_and_end_together_are_glides_too(cx: &mut TestAppContext) {
    // An agent starts three reads in a breath, and they end in a breath: they are one line that counts them (`Calls::Grouped`, the look a person has), and the line that the first of them made
    // is the same line when the last of them ends. (With a row for each call the words that came before the calls fold into the run when the answer begins, which is that look's own move.)
    let mut stage = Stage::open_grouped(cx, finished(6), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Read the three files", false);
    stage.frames(cx, 40);
    let from = stage.rec.frames.len();
    stage.tell(cx, &[Event::Working { doing: None, secs: 0 }]);
    stage.stream(cx, "I will read the three files in one go.", 4, true);
    for (n, file) in ["src/a.rs", "src/b.rs", "src/c.rs"].into_iter().enumerate() {
        stage.tell(cx, &[began(&format!("p{n}"), &format!("Read {file}"), "read")]);
        stage.frame(cx);
        stage.frame(cx);
    }
    stage.frames(cx, 20);
    for (n, file) in ["src/a.rs", "src/b.rs", "src/c.rs"].into_iter().enumerate() {
        stage.tell(cx, &[Event::ToolEnded { id: format!("p{n}"), title: format!("Read {file}"), ok: true, details: Vec::new(), stopped: false }]);
        stage.frame(cx);
    }
    stage.frames(cx, 24);
    stage.stream(cx, "All three say the same thing.", 5, true);
    stage.end(cx);
    let frames = &stage.rec.frames;
    assert!(most_layered_in(&frames[from..]) <= LAYER, "a row was drawn over another by {} points", most_layered_in(&frames[from..]));
    let faults = faults_of(frames, from);
    assert!(
        faults.is_empty(),
        "{} moves of old rows that are no glide:\n{}\n{}",
        faults.len(),
        faults.iter().take(12).cloned().collect::<Vec<_>>().join("\n"),
        around_the_largest_move(frames, from)
    );
}

#[gpui_kit::test]
fn the_end_of_a_turn_comes_in_over_a_few_frames_and_not_in_one(cx: &mut TestAppContext) {
    let mut stage = Stage::open(cx, finished(6), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Say what the list does", false);
    stage.frames(cx, 40);
    stage.tell(cx, &[Event::Working { doing: None, secs: 0 }]);
    stage.stream(cx, &long_answer(), 7, true);
    stage.frames(cx, 30);
    let at = stage.rec.frames.len();
    stage.tell(cx, &[done()]);
    stage.frames(cx, 30);
    let frames = &stage.rec.frames;
    // The old rows that are there before the footer comes: how far the answer's last row went in the first frame of the end and in all of it.
    let tops = tops_of(frames, at.saturating_sub(1));
    let last_row = tops.iter().filter(|(_, ways)| ways.len() >= 20).map(|(key, _)| *key).max().expect("rows were drawn");
    let ways = &tops[&last_row];
    let total = ways.last().unwrap().1 - ways[0].1;
    let first = ways[1].1 - ways[0].1;
    let biggest = ways.windows(2).map(|pair| (pair[1].1 - pair[0].1).abs()).fold(0.0, f32::max);
    let way: Vec<String> = ways.windows(2).map(|pair| format!("{:+.0}", pair[1].1 - pair[0].1)).collect();
    assert!(total.abs() > 8.0, "the footer and what comes with it moved the rows by {total}: {}", way.join(" "));
    assert!(biggest <= 0.6 * total.abs() + 2.0, "the largest frame of the end moved a row by {biggest} of {total}, the first by {first}: not a glide: {}", way.join(" "));
}

#[gpui_kit::test]
fn a_reader_who_scrolled_up_is_not_moved_by_what_the_agent_does_at_the_end(cx: &mut TestAppContext) {
    let mut stage = Stage::open_grouped(cx, finished(14), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Fix the timeout so that it is read once", false);
    stage.frames(cx, 40);
    stage.tell(cx, &[Event::Working { doing: None, secs: 0 }]);
    stage.stream(cx, "I will look at where the timeout is read first.", 8, true);
    // The hand turns the wheel up by a good deal: the reader is away from the end.
    stage.wheel(cx, 600.0);
    stage.frames(cx, 30);
    let from = stage.rec.frames.len();
    assert!(stage.rec.frames.last().and_then(|frame| frame.list).is_some_and(|list| !list.follows), "the list lets the reader go");
    stage.tell(cx, &[plan(0)]);
    stage.frames(cx, 10);
    stage.tell(cx, &[began("c1", "Run cargo test --release resume", "execute")]);
    stage.frames(cx, 30);
    let output = (1..=14).map(|n| format!("test resume::case_{n} ... ok")).collect::<Vec<_>>().join("\n");
    stage.tell(cx, &[Event::ToolEnded { id: "c1".into(), title: "Run cargo test --release resume".into(), ok: true, details: vec![Detail::Output(output)], stopped: false }]);
    stage.frames(cx, 24);
    stage.tell(cx, &[plan(3)]);
    stage.frames(cx, 24);
    stage.stream(cx, &long_answer(), 9, true);
    stage.end(cx);
    let frames = &stage.rec.frames;
    for (key, tops) in tops_of(frames, from) {
        let first = tops[0].1;
        for (at, top) in &tops {
            assert!((top - first).abs() <= 0.5, "row {}.{} moved from {first} to {top} in frame {at} while the reader was away from the end", key.0, key.1);
        }
    }
}
