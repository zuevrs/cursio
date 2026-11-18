//! The record of a page that jumped. The window keeps one small file, `scroll-jumps.jsonl` in its home, and puts a line into it for each frame in which the
//! rows in sight moved by more than the hand gave them: the Thread that jumps under a reader's fingers is told by people and seen in recordings, and until now
//! nothing said, in the window itself, which frame it was, what the hand had given in it and which row stood at the top. It is always on and costs nothing
//! while nothing is wrong: each frame the few rows at the top of the list are read from the model that the list keeps (where each stood when it was laid out)
//! and set beside those of the frame before, which is a handful of reads and no allocation. Nothing is written or kept, no frame is asked for, no view is
//! made to notify: the look is made in the frame that is drawn anyway.
//!
//! What a hand gave is counted where the list is moved (`Hand`): the pad and the scrollbar (`Padded::set_offset`, `Thumb::set_offset`) and every step of a
//! glide (`scroll_by`), in points, later in the Thread when it is more than nothing. A frame is a JUMP when the topmost row that both looks have stands more than
//! `BEYOND` points from where the hand allowed it to be: the hand's own way, and nothing at all (a list at its end gives less than the hand did), are both allowed.
//! It is the topmost row that says it: the list keeps the row at the top of the sight and a distance into it, so that a row that changes under it leaves it where
//! it stands, and what is below may move by the very change that made it (a card that opens pushes what is under it down), which is no jump of the page.
//!
//! Where the list is put on a place on purpose (a jump to a row, to the end, a new Thread) the frame is no jump, and where the Thread follows its end the rows are not
//! read, as they move by design. A row at or after one that was replaced since the last look is another row and is left out of it.
//!
//! A line is one JSON object and NEVER holds a word of the Thread, only numbers, the name of the list and a tag for the cause where one is known:
//!
//! ```text
//! {"t":1763422045123,"list":"chat-list","hand":0.0,"moved":-31.5,"beyond":-31.5,"row":14,"kind":"answer","top":13,"h":412.5,"rows":402,"measured":9,"unmeasured":0,"why":"anchor"}
//! ```
//!
//! `t` is the time (milliseconds since the epoch), `hand` what the hand gave since the last look, `moved` how far the row moved, `beyond` how far that is from what the
//! hand allowed, `row` the row that was judged (the topmost one that both looks have) and `kind` what kind of row it is, one word of `KINDS` (told by the list's owner, who knows
//! its rows: an answer, a thought, the line of a run of work, a call, a message of the person, a picture, the foot of a turn, or `other`; never a word of the Thread), and `top` the
//! row at the top of the list, `h` the height of that row, `rows` how many rows the list has, `measured` and `unmeasured` how many of the (at most `COUNTED`) rows from the top down
//! are measured or not, and `why` what is known of the cause:
//! `anchor` (the row at the top is another one than at the last look: the list moved on into a row that it had measured before), `remeasure` or `remeasure-above` (rows
//! were measured again since the last look, in sight or over it), `width` (the pane's width changed), `none` (nothing of that is known).
//!
//! The file never holds more than `MOST_LINES` lines: past them the older half goes (as the log of a hand does, `scroll_log`). It is written whole, never part of it
//! (`atomic_file::write_quick`), at most ten times a second.

use gpui_kit::{ElementId, ListState};
use std::cell::Cell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// How far from where the hand allowed it a row may stand before the frame is a jump, in points: a line of text is about 20 of them, and three is what an eye sees as a start.
pub(super) const BEYOND: f32 = 3.0;

/// The kinds of row that a line may tell (`"kind"`): one word each, from a table and never from the Thread. `other` is every row that is none of the seven (a note, a plan, a question).
pub(in crate::chat_ui) const KINDS: [&str; 8] = ["answer", "thought", "run", "tool", "user", "picture", "footer", "other"];

/// How many rows are read in each frame, from the one at the top of the list down (fewer when the foot of the list comes first): the rows in sight of a Thread are a handful.
pub(super) const LOOKED: usize = 8;

/// The most lines the file holds: past it the older half goes.
const MOST_LINES: usize = 200;

/// How many rows from the top are told measured or not in a line: a Thread of thousands of rows is not walked to its end for a line that a bug may ask for in every frame.
const COUNTED: usize = 256;

/// The least time between two writes of the file: a page that jumps in every frame writes the file ten times a second, not sixty (the lines wait in memory and go with the next write).
const WRITE_GAP: Duration = Duration::from_millis(100);

/// The least that a hand gives, in points, to be a hand that takes the list up, and for how many frames after it the list is taken to be going up (`Jumps::climbing`).
const CLIMB_LEAST: f32 = 0.5;
const CLIMB_FRAMES: u8 = 12;

/// The file, in the window's home.
const FILE: &str = "scroll-jumps.jsonl";

/// One row in sight: its number in the list, and where its top stood from the top of the list's box, in points.
type Row = (usize, f32);

/// What a hand gave the list since the last look, in points, later in the Thread when it is more than nothing: the one number that the movers of the list add to and the look
/// takes. It is shared, for the handles that the scrollbar and the wheel move the list by are made again in each frame, and it is no more than a cell.
#[derive(Clone, Default)]
pub(super) struct Hand(Rc<Cell<f32>>);

impl Hand {
    /// The hand gave `by` points more.
    pub(super) fn give(&self, by: f32) {
        self.0.set(self.0.get() + by);
    }

    /// What was given since the last time, and nothing after it.
    fn take(&self) -> f32 {
        self.0.replace(0.0)
    }
}

/// How far `moved` is from the way that the hand allowed, `allowed` being what the hand gave with its sign turned (rows go up where the hand goes later in the Thread): nought for a
/// move inside the way from nothing to the hand's own, the distance from the nearer end of it for one outside.
pub(super) fn beyond(moved: f32, allowed: f32) -> f32 {
    let (least, most) = (allowed.min(0.0), allowed.max(0.0));
    if moved < least {
        moved - least
    } else if moved > most {
        moved - most
    } else {
        0.0
    }
}

/// A frame that jumped, as far as the rows say it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Found {
    /// The row that was judged: the topmost that both looks have.
    pub row: usize,
    /// How far it moved, in points (negative where it went up).
    pub moved: f32,
    /// How far that is from what the hand allowed.
    pub beyond: f32,
}

/// The frame between two looks, judged. `before` and `now` hold the rows in sight in each, from the top down; `hand` is what was given between them; rows from `stable` on were
/// replaced since the first look and are no longer the rows that they were. None where nothing jumped, where no row is in both and where the topmost one that is has been replaced.
pub(super) fn judge(before: &[Row], now: &[Row], hand: f32, stable: Option<usize>) -> Option<Found> {
    let (mut at, mut to) = (0, 0);
    while at < before.len() && to < now.len() {
        match before[at].0.cmp(&now[to].0) {
            std::cmp::Ordering::Less => at += 1,
            std::cmp::Ordering::Greater => to += 1,
            std::cmp::Ordering::Equal => {
                let row = before[at].0;
                if stable.is_some_and(|stable| row >= stable) {
                    return None;
                }
                let moved = now[to].1 - before[at].1;
                let beyond = beyond(moved, -hand);
                return (beyond.abs() > BEYOND).then_some(Found { row, moved, beyond });
            }
        }
    }
    None
}

/// How many frames the list is taken to be going up for after a look in which the hand gave `hand` (the way up is below nothing), when it was `was` before.
fn climbing_after(was: u8, hand: f32) -> u8 {
    if hand < -CLIMB_LEAST { CLIMB_FRAMES } else { was.saturating_sub(1) }
}

/// What is told of a jump: the line of the file, before it is a line.
pub(super) struct Told {
    pub at_ms: u64,
    pub list: String,
    pub hand: f32,
    pub found: Found,
    pub top: usize,
    pub height: f32,
    pub rows: usize,
    pub measured: usize,
    pub unmeasured: usize,
    pub why: &'static str,
    /// The kind of the row that was judged, a word of `KINDS` (any other word is told as `other`).
    pub kind: &'static str,
}

impl Told {
    /// The line, with no line end. The name of the list keeps the letters, digits and dashes of it: nothing in it needs a quote.
    pub(super) fn json(&self) -> String {
        let list: String = self.list.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.')).collect();
        let mut line = String::from("{");
        field(&mut line, "t", self.at_ms);
        field(&mut line, "list", format_args!("\"{list}\""));
        field(&mut line, "hand", format_args!("{:.1}", self.hand));
        field(&mut line, "moved", format_args!("{:.1}", self.found.moved));
        field(&mut line, "beyond", format_args!("{:.1}", self.found.beyond));
        field(&mut line, "row", self.found.row);
        field(&mut line, "kind", format_args!("\"{}\"", KINDS.iter().find(|kind| **kind == self.kind).unwrap_or(&"other")));
        field(&mut line, "top", self.top);
        field(&mut line, "h", format_args!("{:.1}", self.height));
        field(&mut line, "rows", self.rows);
        field(&mut line, "measured", self.measured);
        field(&mut line, "unmeasured", self.unmeasured);
        field(&mut line, "why", format_args!("\"{}\"", self.why));
        // The comma of the last field is the end of the line's body.
        line.pop();
        line.push('}');
        line
    }
}

/// One `"key":value,` at the end of a line that is being made (the line is made of these, so that no text of it is a sentence of the window).
fn field(line: &mut String, key: &str, value: impl std::fmt::Display) {
    use std::fmt::Write as _;
    let _ = write!(line, "\"{key}\":{value},");
}

/// What one list keeps between its looks.
#[derive(Default)]
pub(super) struct Jumps {
    hand: Hand,
    /// The rows in sight at the last look, from the top down, and the ones that are being read; the two are swapped, so that a look makes no allocation after the first.
    seen: Vec<Row>,
    now: Vec<Row>,
    /// The size of the list's box and its padding at the last look: a pane that has another size, or a list that has other padding, puts its rows elsewhere without a hand.
    size: (f32, f32),
    padding: f32,
    /// The row at the top of the list at the last look.
    top: usize,
    /// A mover that puts the list on a place on purpose has moved it since the last look.
    excused: bool,
    /// The first row that was replaced since the last look, if one was.
    stable: Option<usize>,
    /// What is known of the cause of a move since the last look; the first thing that was said stands.
    why: Option<&'static str>,
    /// How many frames more the list is taken to be going up: a hand that gave less than nothing (the way up) sets it, and each look that has no such hand takes one off.
    climbing_for: u8,
}

impl Jumps {
    /// The handle that a mover of the list gives the hand's points to.
    pub(super) fn hand(&self) -> Hand {
        self.hand.clone()
    }

    /// The hand gave `by` points more (a step of a glide that `scroll_by` took).
    pub(super) fn gave(&self, by: f32) {
        self.hand.give(by);
    }

    /// Whether a hand took the list up in this frame or in one of the few before it: the rows that it is about to come to are the ones to keep as tall as they are (`keep_fresh`).
    pub(super) fn climbing(&self) -> bool {
        self.climbing_for > 0
    }

    /// The list was put on a place on purpose (a jump to a row, to the end, a new Thread): the frame is no jump.
    pub(super) fn excuse(&mut self) {
        self.excused = true;
    }

    /// The rows from `row` on were replaced: they are no rows that the last look knows.
    pub(super) fn replaced_from(&mut self, row: usize) {
        self.stable = Some(self.stable.map_or(row, |was| was.min(row)));
    }

    /// What is known of the cause of what moved since the last look.
    pub(super) fn cause(&mut self, why: &'static str) {
        self.why.get_or_insert(why);
    }

    /// Reads the rows in sight of `list` in the frame that is being built (they stand as the last frame laid them out, moved by whatever the hand did since), judges them against
    /// the rows of the look before, and tells the record of a jump. `padding` is the list's own, `name` its element's.
    pub(super) fn look(&mut self, list: &ListState, padding: f32, name: &ElementId, kind: &dyn Fn(usize) -> &'static str) {
        let hand = self.hand.take();
        self.climbing_for = climbing_after(self.climbing_for, hand);
        let viewport = list.viewport_bounds();
        let size = (f32::from(viewport.size.width), f32::from(viewport.size.height));
        let at = list.logical_scroll_top();
        // A list whose rows fit in its box has nothing to scroll, and a Thread that follows its end is put at the end by every frame: neither is read.
        let reads = size.1 > 0.0 && !list.is_following_tail() && f32::from(list.max_offset_for_scrollbar().y) > 0.0;
        self.now.clear();
        if reads {
            let (head, foot) = (f32::from(viewport.top()), f32::from(viewport.bottom()));
            for row in at.item_ix..(at.item_ix + LOOKED).min(list.item_count()) {
                let Some(bounds) = list.bounds_for_item(row) else { break };
                self.now.push((row, f32::from(bounds.top()) - head));
                if f32::from(bounds.bottom()) >= foot {
                    break;
                }
            }
        }
        if reads && !self.excused && padding == self.padding && let Some(found) = judge(&self.seen, &self.now, hand, self.stable) {
            self.say(list, name, hand, (found, kind(found.row)), at.item_ix, size);
        }
        std::mem::swap(&mut self.seen, &mut self.now);
        (self.size, self.padding, self.top) = (size, padding, at.item_ix);
        (self.excused, self.stable, self.why) = (false, None, None);
        flush_if_dirty();
    }

    /// How many rows the last look read.
    #[cfg(test)]
    pub(super) fn rows_read(&self) -> usize {
        self.seen.len()
    }

    /// A line for `found` (the frame's jump and the kind of the row that was judged), with what is known of the list: the cause that was said, or that the list went on into another row, or
    /// that its width changed.
    fn say(&self, list: &ListState, name: &ElementId, hand: f32, (found, kind): (Found, &'static str), top: usize, size: (f32, f32)) {
        let why = self.why.unwrap_or(if size.0 != self.size.0 {
            "width"
        } else if top != self.top {
            "anchor"
        } else {
            "none"
        });
        let rows = list.item_count();
        let measured = (top..(top + COUNTED).min(rows)).filter(|row| list.bounds_for_item(*row).is_some()).count();
        let counted = (top + COUNTED).min(rows).saturating_sub(top);
        let height = list.bounds_for_item(top).map_or(0.0, |bounds| f32::from(bounds.size.height));
        let told = Told { at_ms: crate::switch_timeline::unix_ms(), list: name.to_string(), hand, found, top, height, rows, measured, unmeasured: counted - measured, why, kind };
        tell(told.json());
    }
}

/// The lines of the file, in memory, and when they were last written.
pub(super) struct Record {
    path: PathBuf,
    lines: VecDeque<String>,
    written: Option<Instant>,
    dirty: bool,
}

impl Record {
    /// A record for the file at `path`, with the lines that the file holds (the newest `MOST_LINES`).
    pub(super) fn new(path: PathBuf) -> Self {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let mut lines: VecDeque<String> = text.lines().filter(|line| !line.is_empty()).map(str::to_string).collect();
        while lines.len() > MOST_LINES {
            lines.pop_front();
        }
        Self { path, lines, written: None, dirty: false }
    }

    /// A line is added. Past `MOST_LINES` the older half goes first; the file is written now unless it was written less than `WRITE_GAP` ago, and then with the next look.
    pub(super) fn add_line(&mut self, line: String) {
        if self.lines.len() >= MOST_LINES {
            self.lines.drain(..MOST_LINES / 2);
        }
        self.lines.push_back(line);
        self.dirty = true;
    }

    /// The file is written whole, if there is something that it does not hold yet and it is time. A file that cannot be written is left: the record never stops the window.
    pub(super) fn flush(&mut self, now: Instant, force: bool) {
        if !self.dirty || !(force || self.written.is_none_or(|at| now.duration_since(at) >= WRITE_GAP)) {
            return;
        }
        let mut text = String::new();
        for line in &self.lines {
            text.push_str(line);
            text.push('\n');
        }
        let _ = crate::atomic_file::write_quick(&self.path, text.as_bytes(), crate::atomic_file::PRIVATE);
        (self.written, self.dirty) = (Some(now), false);
    }

    /// What the record holds now.
    #[cfg(test)]
    pub(super) fn lines(&self) -> Vec<String> {
        self.lines.iter().cloned().collect()
    }
}

/// Whether the window's record holds lines that the file does not: the look that has nothing to write asks this and nothing else, so that it opens no file and takes no lock.
static DIRTY: AtomicBool = AtomicBool::new(false);

/// The window's own record, behind a lock (a window is one thread, a test process has many): it is made, and the file read, at the first line that is told.
fn record() -> MutexGuard<'static, Record> {
    static RECORD: OnceLock<Mutex<Record>> = OnceLock::new();
    RECORD.get_or_init(|| Mutex::new(Record::new(crate::config::data_dir().join(FILE)))).lock().unwrap_or_else(PoisonError::into_inner)
}

// The lines that this thread told, for a test that must not hear the lines of the tests that run beside it: the window's record is one for the whole process.
#[cfg(test)]
thread_local! {
    static HERE: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A line is told to the window's record, which writes the file unless it did a moment ago.
fn tell(line: String) {
    #[cfg(test)]
    HERE.with_borrow_mut(|here| here.push(line.clone()));
    let mut record = record();
    record.add_line(line);
    record.flush(Instant::now(), false);
    DIRTY.store(record.dirty, Ordering::Relaxed);
}

/// Lines that waited for the gap are written, if it is over.
fn flush_if_dirty() {
    if DIRTY.load(Ordering::Relaxed) {
        let mut record = record();
        record.flush(Instant::now(), false);
        DIRTY.store(record.dirty, Ordering::Relaxed);
    }
}

/// The lines that this thread told to the record, for a test.
#[cfg(test)]
pub(in crate::chat_ui) fn told_here() -> Vec<String> {
    HERE.with_borrow(|here| here.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-scroll-jumps-{}-{name}", std::process::id()));
        let _ = std::fs::remove_file(&dir);
        dir
    }

    fn told(found: Found, why: &'static str) -> Told {
        Told { at_ms: 1_763_422_045_123, list: "chat-list".into(), hand: 8.0, found, top: 13, height: 412.5, rows: 402, measured: 9, unmeasured: 1, why, kind: "answer" }
    }

    #[test]
    fn a_list_is_going_up_for_some_frames_after_a_hand_that_took_it_up_and_never_after_one_that_took_it_down() {
        let mut climbing = 0;
        climbing = climbing_after(climbing, 3.0);
        assert_eq!(climbing, 0, "a hand that took the list down is not a climb");
        climbing = climbing_after(climbing, -0.2);
        assert_eq!(climbing, 0, "a hair of a hand is not one either");
        climbing = climbing_after(climbing, -8.0);
        assert_eq!(climbing, CLIMB_FRAMES);
        for left in (0..CLIMB_FRAMES).rev() {
            climbing = climbing_after(climbing, 0.0);
            assert_eq!(climbing, left, "each frame with no hand takes one off");
        }
        assert_eq!(climbing_after(climbing, 0.0), 0, "and it stops at nothing");
        assert_eq!(climbing_after(5, 12.0), 4, "a hand the other way does not begin it again");
    }

    #[test]
    fn a_row_that_moved_by_what_the_hand_gave_is_no_jump() {
        // The hand gave 25 points later in the Thread: the rows went up by 25.
        assert_eq!(judge(&[(10, 40.0), (11, 140.0)], &[(10, 15.0), (11, 115.0)], 25.0, None), None);
        // The hand gave 8 points earlier in the Thread: the rows went down by 8.
        assert_eq!(judge(&[(10, 40.0)], &[(10, 48.0)], -8.0, None), None);
        // The hand gave nothing and nothing moved.
        assert_eq!(judge(&[(10, 40.0)], &[(10, 40.0)], 0.0, None), None);
    }

    #[test]
    fn a_row_that_moved_by_more_than_the_hand_gave_is_a_jump_and_says_how_far() {
        // 8 points were given and the row went up by 39: 31 points more than the hand allowed.
        let found = judge(&[(10, 40.0)], &[(10, 1.0)], 8.0, None).expect("a jump");
        assert_eq!((found.row, found.moved, found.beyond), (10, -39.0, -31.0));
        // The hand gave nothing and the row went down by 17.
        let found = judge(&[(10, 40.0)], &[(10, 57.0)], 0.0, None).expect("a jump");
        assert_eq!((found.moved, found.beyond), (17.0, 17.0));
        // Against the way of the hand: it went later and the row went down.
        let found = judge(&[(10, 40.0)], &[(10, 50.0)], 8.0, None).expect("a jump");
        assert_eq!((found.moved, found.beyond), (10.0, 10.0));
    }

    #[test]
    fn a_list_that_gave_less_than_the_hand_did_is_no_jump_and_three_points_over_is_not_one_either() {
        // The list was at its end: the hand gave 40, the rows went up by 10 and no more.
        assert_eq!(judge(&[(10, 40.0)], &[(10, 30.0)], 40.0, None), None);
        // The way of the hand's own and 2.9 points past it.
        assert_eq!(judge(&[(10, 40.0)], &[(10, 40.0 - 8.0 - 2.9)], 8.0, None), None);
        assert!(judge(&[(10, 40.0)], &[(10, 40.0 - 8.0 - 3.1)], 8.0, None).is_some());
    }

    #[test]
    fn the_topmost_row_that_both_looks_have_is_the_one_that_is_judged() {
        // The list went on into another row: row 10 is gone from the top, rows 11 and 12 are in both looks, and row 12 jumped but row 11 did not.
        assert_eq!(judge(&[(10, -20.0), (11, 60.0), (12, 160.0)], &[(11, 52.0), (12, 100.0), (13, 300.0)], 8.0, None), None);
        // And where row 11 jumped, it is the one told.
        let found = judge(&[(10, -20.0), (11, 60.0), (12, 160.0)], &[(11, 12.0), (12, 152.0)], 8.0, None).expect("a jump");
        assert_eq!(found.row, 11);
        // No row in both: nothing to say.
        assert_eq!(judge(&[(10, 0.0)], &[(14, 0.0)], 0.0, None), None);
        assert_eq!(judge(&[], &[(14, 0.0)], 0.0, None), None);
    }

    #[test]
    fn rows_that_were_replaced_since_the_last_look_are_not_judged() {
        let (before, now) = ([(10, 40.0), (11, 140.0)], [(10, 40.0), (11, 400.0)]);
        // Row 11 and the ones after it are other rows now: row 10, which was not replaced, did not move.
        assert_eq!(judge(&before, &now, 0.0, Some(11)), None);
        // Where the topmost row itself was replaced, there is nothing that is known of the others either.
        assert_eq!(judge(&[(10, 40.0), (11, 140.0)], &[(10, 90.0), (11, 190.0)], 0.0, Some(10)), None);
        assert!(judge(&before, &[(10, 90.0), (11, 190.0)], 0.0, Some(12)).is_some(), "a replaced row further down does not excuse the one at the top");
    }

    #[test]
    fn a_line_says_the_numbers_and_never_a_word_of_the_thread() {
        let found = Found { row: 14, moved: -31.54, beyond: -23.5 };
        assert_eq!(
            told(found, "anchor").json(),
            r#"{"t":1763422045123,"list":"chat-list","hand":8.0,"moved":-31.5,"beyond":-23.5,"row":14,"kind":"answer","top":13,"h":412.5,"rows":402,"measured":9,"unmeasured":1,"why":"anchor"}"#
        );
        // A name with a quote or a line end in it cannot break the line.
        let mut odd = told(found, "none");
        odd.list = "a\"b\nc".into();
        assert_eq!(odd.json().lines().count(), 1);
        assert!(odd.json().contains(r#""list":"abc""#), "{}", odd.json());
        // The kind is a word of the table, whatever the list's owner says: every word of it is told as it is, and any other as `other`.
        for kind in KINDS {
            let mut one = told(found, "none");
            one.kind = kind;
            assert!(one.json().contains(&format!(r#""row":14,"kind":"{kind}","top":13,"#)), "{}", one.json());
        }
        let mut words = told(found, "none");
        words.kind = "the answer about the weather, row 14";
        assert!(words.json().contains(r#""row":14,"kind":"other","top":13,"#), "a word that is not of the table is not told: {}", words.json());
    }

    #[test]
    fn a_record_writes_the_file_whole_with_a_line_for_each_jump() {
        let file = scratch("whole");
        let mut record = Record::new(file.clone());
        record.add_line("one".into());
        record.add_line("two".into());
        record.flush(Instant::now(), true);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\ntwo\n");
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_record_keeps_the_lines_that_the_file_held_and_drops_the_older_half_past_the_most() {
        let file = scratch("half");
        let old: String = (0..MOST_LINES + 40).map(|n| format!("old {n}\n")).collect();
        std::fs::write(&file, old).unwrap();
        let mut record = Record::new(file.clone());
        assert_eq!(record.lines().len(), MOST_LINES, "a file that held more is cut to the newest lines when it is read");
        assert_eq!(record.lines()[0], "old 40");
        record.add_line("new 0".into());
        let kept = record.lines();
        assert!(kept.len() <= MOST_LINES && kept.len() > MOST_LINES / 2, "the older half went: {} lines", kept.len());
        assert_eq!(kept.last().unwrap(), "new 0", "the newest line is the last");
        assert_eq!(kept[0], format!("old {}", 40 + MOST_LINES / 2), "the half that went was the older one");
        for n in 1..=MOST_LINES * 3 {
            record.add_line(format!("new {n}"));
            assert!(record.lines().len() <= MOST_LINES, "never more than the most");
        }
        record.flush(Instant::now(), true);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.lines().count() <= MOST_LINES);
        assert!(text.ends_with(&format!("new {}\n", MOST_LINES * 3)));
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_record_writes_at_most_ten_times_a_second_and_the_lines_that_waited_go_with_the_next() {
        let file = scratch("gap");
        let mut record = Record::new(file.clone());
        let start = Instant::now();
        record.add_line("a".into());
        record.flush(start, false);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "a\n", "the first line is written at once");
        record.add_line("b".into());
        record.flush(start + WRITE_GAP / 2, false);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "a\n", "a line that comes within the gap waits");
        assert!(record.dirty, "and the record knows that it has more than the file");
        record.flush(start + WRITE_GAP, false);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "a\nb\n", "it goes with the next write");
        assert!(!record.dirty);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_record_that_cannot_be_written_does_not_stop_the_window() {
        // A file where a folder should be: the write fails, and the lines are still the record's.
        let blocker = scratch("blocker");
        std::fs::write(&blocker, "x").unwrap();
        let mut record = Record::new(blocker.join("under"));
        record.add_line("one".into());
        record.flush(Instant::now(), true);
        assert_eq!(record.lines(), vec!["one".to_string()]);
        let _ = std::fs::remove_file(&blocker);
    }
}
