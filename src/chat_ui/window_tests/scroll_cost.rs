//! What a frame of a scroll costs the Thread in rows (`scroller.rs`; the list builds the rows that the frame draws, and it is the rows' elements that a frame pays for): a frame that a hand
//! moved builds the rows that are in view and only a few more, the rows that the list lays out round its box and has measured are not built again, and the move does not change the rows.
//! The rows of a frame are what the record of the slow frames counts (`slow_frames`: the line of a frame that took longer than the least, which these walks make nought), so the numbers
//! here are the numbers that the window writes for his own frames, a count of rows and never a time (a time is a frame script's: `thread_rich_scroll_frames.sh`).

use super::scroll_scan::{BIG, Opened, Wheel};
use super::scroll_walks::{Front, open_the_thread};
use super::*;
use crate::chat_ui::slow_frames;

/// Every frame is told in this thread while this lives, and the least that a frame takes goes back to what it is when it ends, well or not.
struct Told;

impl Told {
    fn every_frame() -> Told {
        slow_frames::tell_every_frame(true);
        Told
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        slow_frames::tell_every_frame(false);
    }
}

/// What the list asked the Thread for in one frame, as the window writes it: the rows built, and how many of them were in view.
#[derive(Clone, Copy, Debug)]
struct Built {
    rows: u64,
    in_view: u64,
}

/// A move of the list by `by` points and the frame after it, and the line that they told: none where nothing was told (a hand did not move the list). The frame that a move asks for may be
/// drawn as the move is dispatched or in the frame after it, so what is read is what was told since before the move.
fn moved_and_drawn(opened: &Opened, cx: &mut TestAppContext, by: f32) -> Option<Built> {
    let had = slow_frames::told_here().len();
    opened.wheel(cx, Wheel::Pixels(by));
    opened.frame(cx);
    let lines = slow_frames::told_here();
    let line = lines.get(had)?;
    let json: serde_json::Value = serde_json::from_str(line).unwrap_or_else(|why| panic!("one JSON object ({why}): {line}"));
    Some(Built { rows: json["built"].as_u64().expect("a number"), in_view: json["sight"].as_u64().expect("a number") })
}

/// How the list's rows changed (`generation`) since `since`.
fn changed(opened: &Opened, cx: &mut TestAppContext, since: u64) -> u64 {
    cx.update(|cx| opened.view.read(cx).list.read(cx).generation()) - since
}

/// The rows that each frame of a pad's walk up through the Thread built, with `by` points to a frame, and how many times the rows of the list changed on the way.
fn walk_up(cx: &mut TestAppContext, by: f32, frames: usize) -> (Vec<Built>, u64) {
    let opened = open_the_thread(cx, BIG, Vec::new());
    let _every = Told::every_frame();
    let first = cx.update(|cx| opened.view.read(cx).list.read(cx).generation());
    let mut built = Vec::new();
    for step in 0..frames {
        built.push(moved_and_drawn(&opened, cx, by).unwrap_or_else(|| panic!("step {step}: the frame that a hand moved is told")));
    }
    let changes = changed(&opened, cx, first);
    (built, changes)
}

/// A frame that a hand moved builds the rows that are in view and few beyond them: the rows over the top that the list measures again while the reader climbs through a row's top
/// (three of them), and the rows that come into the list's overdraw at an end, which are built once as they come (two in a frame at most, and three for a part of a frame that crosses a tall row).
/// Rows that were measured and are not in view are not built again, so the work of a frame is the pane's, and not the Thread's: the Thread of these walks has more than four hundred rows.
const BEYOND: u64 = 3 + 5;

#[gpui_kit::test]
fn a_frame_of_a_pad_builds_the_rows_in_view_and_no_more_than_a_few_beyond_them_and_changes_no_row(cx: &mut TestAppContext) {
    let _front = Front::told();
    let (built, changes) = walk_up(cx, 8.0, 240);
    let most_beyond = built.iter().map(|frame| frame.rows - frame.in_view).max().unwrap_or(0);
    let (least_in_view, most_in_view) = built.iter().fold((u64::MAX, 0), |(least, most), frame| (least.min(frame.in_view), most.max(frame.in_view)));
    let mean = built.iter().map(|frame| frame.rows).sum::<u64>() as f64 / built.len() as f64;
    eprintln!("a pad of 8 points, 240 frames: rows built a frame {mean:.1} on average, {least_in_view} to {most_in_view} of them in view, at most {most_beyond} beyond it; rows changed {changes} times");
    assert_eq!(changes, 0, "a move of the list is no change of its rows");
    assert!(least_in_view >= 1, "a frame builds the rows that it draws: {built:?}");
    assert!(most_beyond <= BEYOND, "a frame of a pad built {most_beyond} rows beyond the view: the rows that were measured are built again, and the cost of a frame grows with them: {built:?}");
}

#[gpui_kit::test]
fn a_frame_of_a_swipe_builds_no_more_rows_than_a_frame_of_a_pad(cx: &mut TestAppContext) {
    let _front = Front::told();
    // A swipe of a hundred and ninety-two points a frame crosses a screen of rows in four frames: the rows that were in view are out of it, so every frame builds new rows, and
    // nothing of them is built twice in a frame.
    let (built, changes) = walk_up(cx, 192.0, 40);
    let most_beyond = built.iter().map(|frame| frame.rows - frame.in_view).max().unwrap_or(0);
    let most = built.iter().map(|frame| frame.rows).max().unwrap_or(0);
    eprintln!("a swipe of 192 points, 40 frames: at most {most} rows built a frame, {most_beyond} of them beyond the view; rows changed {changes} times");
    assert_eq!(changes, 0, "a move of the list is no change of its rows");
    // The pane shows a few rows, a swipe that is a quarter of it brings in as many more at each end, and the list's overdraw is measured once for each row that enters it.
    assert!(most_beyond <= BEYOND + 8, "a frame of a swipe built {most_beyond} rows beyond the view: {built:?}");
    assert!(most <= 40, "a frame built {most} rows: far from the rows of the Thread, which has more than four hundred: {built:?}");
}
