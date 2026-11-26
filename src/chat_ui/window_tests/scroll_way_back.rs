//! The way back (`fix162_thread_scroll_jumps`, t4). The owner's recording showed a reader who scrolls down to the end arrive there in two
//! steps of about 40 points after a few small ones, and the way back to the latest still drawn in the frame in which the footer was already
//! at the field. This file draws the way back by hand: the reader is above the end, the hand gives small events downward (one in each frame,
//! or one in three) or ONE big event that is more than the whole way, and each frame says how far the rows went, whether the list says it is
//! scrolled up, and whether the way back to the latest was drawn.
//!
//! What it holds: no frame moves the rows by more than the hand gave in the event that the frame heard (a frame with no event moves them by
//! nothing, or goes on with the ease-out of a room, which is a run of frames and never ONE; but since `build120_thread_calm`, t4, the frame in which
//! the list arrives at the end may go up to `scroller::RETAKE` points more, as a hand that lands within that of the end is at the end), the way back to the latest and the list agree
//! about where the end is in every frame, and ONE event that is more than the whole way brings the list to its end in the frame that hears it
//! (with the library's range it stops 40 points short of the end, the list says it is still scrolled up, and the way back to the latest stays).
//! A frame that is read from nothing that can be believed is left out of the first of these and the line of the table ends in `?` (`Way::over`).
//! The tables of the scan are written by the same runs (`CURSIO_SCAN_TSV`).
//!
//! Mended to the new fact (build308, F02): the Thread has a band at its ends again, and an event that is more than the whole way throws the edge out past the
//! end and back, which is motion that is not the hand's. These runs measure what the HAND moves the rows by, so they hold the band still (`scroller::band_still`);
//! what the band adds to the same event is pinned with its own numbers in `thread_rubber_band.rs`.

use super::scroll_scan::*;
use super::scroll_scan::Step;
use super::*;

/// One frame of a way back.
#[derive(Clone, Debug)]
pub(super) struct Frame {
    /// The points that the hand gave in the event that this frame heard; none for a frame that heard nothing.
    pub heard: f32,
    pub step: Step,
    /// What the list said in this frame: scrolled up, following its end.
    pub up: bool,
    pub follows: bool,
    /// The way back to the latest was drawn in this frame.
    pub pill: bool,
    /// The line that says New stood in this frame.
    pub line: bool,
    /// The card that sticks to the top stood in this frame.
    pub sticky: bool,
}

/// What the hand does on the way back: small events, one in each `every` frames, or ONE event of more than the whole way.
#[derive(Clone, Copy, Debug)]
pub(super) enum Back {
    Steps { by: f32, every: usize },
    One,
}

impl Back {
    pub(super) fn label(self) -> String {
        match self {
            Back::Steps { by, every } => format!("{by}/{every}"),
            Back::One => "one".to_string(),
        }
    }
}

/// The frames of a way back from where the reader is until the list says it is at the end and nothing has moved for 40 frames (twice what the
/// slowest ease of the window takes).
pub(super) fn come_back(opened: &Opened, cx: &mut TestAppContext, from: f32, back: Back) -> Vec<Frame> {
    let mut frames: Vec<Frame> = Vec::new();
    let mut last = opened.draw(cx);
    for k in 0..400 {
        let heard = match back {
            Back::Steps { by, every } if k % every == 0 => by,
            Back::One if k == 0 => from + 500.0,
            _ => 0.0,
        };
        if heard > 0.0 {
            opened.wheel(cx, Wheel::Pixels(-heard));
        }
        let now = opened.frame(cx);
        frames.push(Frame { heard, step: last.step_to(&now), up: now.up, follows: now.follows, pill: now.pill, line: now.line.is_some(), sticky: now.sticky.is_some() });
        last = now;
        let quiet = frames.len() > 40 && frames.iter().rev().take(40).all(|frame| frame.step.scroll.abs() < 0.5);
        if quiet && !last.up {
            break;
        }
    }
    frames
}

/// What a way back came to, in the numbers that the table and the tests read.
pub(super) struct Way {
    pub frames: Vec<Frame>,
}

impl Way {
    /// The frames that moved the rows by more than the hand gave them (a point of leeway), with what the hand gave and what the rows did. A frame
    /// that is read from nothing that can be believed (`Step::reliable`: no row that is ONE row of the list was drawn in it and in the one before,
    /// and no end of a block) says nothing and is left out. The span of an item that is a row for each block takes the top of the first block that
    /// was drawn, so when that block goes out of the box the item's top goes by the height of a block while no row has moved but by what the hand
    /// gave: in the recording with the drawer of to-dos and with the find strip, 300 points above the end, one frame reads +110 more than the hand
    /// gave, and the hand went about 410 points (205 events of 2, 52 of 8, 11 of 40) to a place that the readout put 300 above. `reliable` tells
    /// that a way has such a frame.
    ///
    /// Mended to the new fact (`build120_thread_calm`, t4): a hand that lands within `scroller::RETAKE` points of the end is at the end, and the frame
    /// in which the list arrives goes those points more than the hand gave. That is the one frame that is let it, and by no more than that.
    pub(super) fn over(&self) -> Vec<(usize, f32, f32)> {
        let arrival = self.arrival();
        self.frames
            .iter()
            .enumerate()
            .filter(|(k, frame)| {
                let retaken = if Some(*k) == arrival { scroller::RETAKE } else { 0.0 };
                frame.step.reliable && frame.step.scroll.abs() > frame.heard + 1.0 + retaken
            })
            .map(|(k, frame)| (k, frame.heard, frame.step.scroll))
            .collect()
    }

    /// The frames among those that moved the rows too far that stand alone: the frames next to them are as the hand left them (a single frame
    /// of a jump, and not a frame of an ease that goes on over several).
    pub(super) fn snaps(&self) -> Vec<(usize, f32, f32)> {
        let quiet = |k: usize| self.frames.get(k).is_none_or(|frame| frame.step.scroll.abs() <= frame.heard + 1.0);
        self.over().into_iter().filter(|(k, ..)| (*k == 0 || quiet(*k - 1)) && quiet(*k + 1)).collect()
    }

    pub(super) fn total(&self) -> f32 {
        self.frames.iter().map(|frame| frame.step.scroll).sum()
    }

    /// The first frame in which the list said it was at the end.
    pub(super) fn arrival(&self) -> Option<usize> {
        self.frames.iter().position(|frame| !frame.up)
    }

    /// What the rows went after the list said it was at the end: the end that the list takes by itself.
    pub(super) fn after_arrival(&self) -> f32 {
        self.arrival().map_or(0.0, |at| self.frames[at + 1..].iter().map(|frame| frame.step.scroll.abs()).sum())
    }

    /// The way back to the latest was drawn in the frame in which the list said it was at the end.
    pub(super) fn pill_at_arrival(&self) -> bool {
        self.arrival().is_some_and(|at| self.frames[at].pill)
    }

    /// The list said it was scrolled up in some frame and the way back to the latest was not drawn in it.
    pub(super) fn pill_missing(&self) -> usize {
        self.frames.iter().filter(|frame| frame.up && !frame.pill).count()
    }

    pub(super) fn reliable(&self) -> bool {
        self.frames.iter().all(|frame| frame.step.reliable || frame.step.scroll.abs() < 0.5)
    }

    /// What a way back does that the hand did not ask for: a frame that moved the rows by more than it was given, a frame in which the way back to
    /// the latest and the list do not agree about the end, a list that never says it is at the end (or, for ONE big event, not in the frame that
    /// heard it), and rows that go on after the list said it had arrived.
    pub(super) fn faults(&self, back: Back) -> Vec<String> {
        let mut faults: Vec<String> = Vec::new();
        for (k, heard, by) in self.over() {
            faults.push(format!("frame {k}: the rows went {by:+.1} and the hand gave {heard:.0}"));
        }
        if let Some((k, frame)) = self.frames.iter().enumerate().find(|(_, frame)| frame.pill != frame.up) {
            faults.push(format!("frame {k}: the list says scrolled up is {} and the way back to the latest is {}", frame.up, if frame.pill { "drawn" } else { "not drawn" }));
        }
        match (back, self.arrival()) {
            (Back::One, Some(0)) => {}
            (Back::One, Some(at)) => faults.push(format!("ONE big event came to the end in frame {at}, and not in the frame that heard it")),
            (_, Some(_)) => {}
            (_, None) => faults.push("the list never said it was at the end".to_string()),
        }
        if self.after_arrival() > 1.0 {
            faults.push(format!("the rows went {:.1} more after the list said it was at the end", self.after_arrival()));
        }
        faults
    }

    /// What changed in frame `k` against the frame before it, as letters: `s` the sticky card came or went, `n` the line that says New did, `p` the way
    /// back to the latest, `u` the list said it was scrolled up or not, `f` it began or left following its end.
    pub(super) fn changes(&self, k: usize) -> String {
        let Some(now) = self.frames.get(k) else { return String::new() };
        let Some(before) = k.checked_sub(1).and_then(|at| self.frames.get(at)) else { return String::new() };
        [('s', now.sticky != before.sticky), ('n', now.line != before.line), ('p', now.pill != before.pill), ('u', now.up != before.up), ('f', now.follows != before.follows)]
            .iter()
            .filter(|(_, changed)| *changed)
            .map(|(letter, _)| *letter)
            .collect()
    }
}

/// The one line of a way back.
fn line(scene: &str, pane: (f32, f32), above: f32, back: Back, way: &Way) -> String {
    let snaps: Vec<String> = way
        .snaps()
        .iter()
        .map(|(k, heard, by)| {
            let changes = way.changes(*k);
            format!("{k}:{by:+.0}/{heard:.0}{}", if changes.is_empty() { String::new() } else { format!("@{changes}") })
        })
        .collect();
    let biggest = way.over().iter().map(|(_, _, by)| *by).fold(0.0_f32, |most, by| if by.abs() > most.abs() { by } else { most });
    format!(
        "{scene}\t{}x{}\t{above:.0}\t{}\t{}\t{:.1}\t{}\t{}\t{biggest:+.1}\t{}\t{}\t{:.1}\t{}{}",
        pane.0,
        pane.1,
        back.label(),
        way.frames.len(),
        way.total(),
        way.over().len(),
        if snaps.is_empty() { "-".to_string() } else { snaps.join(" ") },
        way.arrival().map_or("never".to_string(), |at| at.to_string()),
        if way.pill_at_arrival() { "pill" } else { "-" },
        way.after_arrival(),
        way.pill_missing(),
        if way.reliable() { "" } else { "\t?" },
    )
}

const FROMS: [f32; 2] = [60.0, 300.0];
const BACKS: [Back; 4] = [Back::Steps { by: 2.0, every: 1 }, Back::Steps { by: 8.0, every: 1 }, Back::Steps { by: 40.0, every: 3 }, Back::One];

/// Every way back from every height in one window of the scene: the rows of the table of the scan, and the rule that holds each of them.
fn table(name: &str, pane: (f32, f32), cx: &mut TestAppContext) {
    let _still = scroller::band_still::ask();
    let opened = scene_named(name).open(cx, pane);
    let mut faults: Vec<String> = Vec::new();
    for from in FROMS {
        for back in BACKS {
            let above = opened.put(cx, Start::Above(from));
            if above < 20.0 {
                continue;
            }
            let way = Way { frames: come_back(&opened, cx, above, back) };
            record(&format!("back\t{}", line(name, pane, above, back, &way)));
            for fault in way.faults(back) {
                faults.push(format!("{name} {}x{}, {above:.0} above the end, hand {}: {fault}", pane.0, pane.1, back.label()));
            }
        }
    }
    assert!(faults.is_empty(), "{} ways back broke the rule:\n{}", faults.len(), faults.join("\n"));
}

#[gpui_kit::test]
fn the_way_back_of_the_recording_with_a_long_answer_is_the_hands_own(cx: &mut TestAppContext) {
    table("rec_long", BIG, cx);
}

#[gpui_kit::test]
fn the_way_back_of_the_recording_with_a_long_answer_and_the_line_that_says_new_is_the_hands_own(cx: &mut TestAppContext) {
    table("rec_long_new", BIG, cx);
}

#[gpui_kit::test]
fn the_way_back_of_the_recording_with_a_short_answer_is_the_hands_own(cx: &mut TestAppContext) {
    table("rec_short", BIG, cx);
}

#[gpui_kit::test]
fn the_way_back_of_the_recording_with_a_short_answer_and_the_line_that_says_new_is_the_hands_own(cx: &mut TestAppContext) {
    table("rec_short_new", BIG, cx);
}

#[gpui_kit::test]
fn the_way_back_of_a_run_of_tool_rows_and_an_open_thought_is_the_hands_own(cx: &mut TestAppContext) {
    table("tools_thought", BIG, cx);
}

#[gpui_kit::test]
fn the_way_back_of_a_turn_at_work_is_the_hands_own(cx: &mut TestAppContext) {
    table("at_work", BIG, cx);
}

#[gpui_kit::test]
fn the_way_back_of_a_turn_at_work_in_a_narrow_pane_is_the_hands_own(cx: &mut TestAppContext) {
    table("at_work", SMALL, cx);
}

#[gpui_kit::test]
fn the_way_back_of_the_recording_with_the_drawer_of_to_dos_is_the_hands_own(cx: &mut TestAppContext) {
    table("todos", BIG, cx);
}

#[gpui_kit::test]
fn the_way_back_of_the_recording_with_the_find_strip_open_is_the_hands_own(cx: &mut TestAppContext) {
    table("find", BIG, cx);
}

#[gpui_kit::test]
fn the_way_back_of_the_recording_with_a_long_answer_in_a_narrow_pane_is_the_hands_own(cx: &mut TestAppContext) {
    table("rec_long", SMALL, cx);
}

#[gpui_kit::test]
fn with_the_range_of_the_library_one_big_event_down_stops_short_of_the_end(cx: &mut TestAppContext) {
    // The way back is the fault of the first event seen from the other side: the mask's range ends where the rows end, so the one event that is more
    // than the whole way takes the list to the end of the rows and no further, and the padding under them is left for a second event. The list
    // says it is still scrolled up in every frame, and the way back to the latest stays.
    let _library = scroller::library_range::ask();
    let _still = scroller::band_still::ask();
    let opened = scene_named("rec_short").open(cx, BIG);
    let above = opened.put(cx, Start::Above(60.0));
    let way = Way { frames: come_back(&opened, cx, above, Back::One) };
    record(&format!("cause\trec_short\t{above:.0} above the end\tONE event down\tthe rows went {:.1}\twith the library's range", way.total()));
    assert_eq!(way.arrival(), None, "the list never said it was at the end after ONE event");
    assert!(way.frames.last().is_some_and(|frame| frame.up && frame.pill), "and the way back to the latest stays");
    assert!((way.total() + (above - (S4 + END))).abs() < 1.5, "the rows went {:.1}: the way to the end of the rows ({:.1}) and not the padding under them", way.total(), above - (S4 + END));
}
