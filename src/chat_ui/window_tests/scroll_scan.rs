//! Does the Thread's list move by what the hand moves it and by no more (`fix162_thread_scroll_jumps`, the scan)? The owner's recording of a
//! finished Thread showed a slow scroll up from the exact end begin with ONE frame in which every row went down by about 41 points, and a
//! way back down that arrived at the end in two steps. The scan builds a Thread of a shape, puts the reader at its end or a little above it,
//! sends ONE wheel event of `d` points and draws frames by hand, 16.7 ms apart, for 600 ms. In each frame it reads where the rows of the
//! list were drawn and says how far the list went: a row that does nothing of its own moves by what the hand moved the list by, so the
//! scroll of a frame is the move that MOST of the rows made, and a row that is one row of the list and moved otherwise is a stray.
//!
//! The numbers of a run are one line of a table: they go to the file that `CURSIO_SCAN_TSV` names (appended, one line for each run) and to the
//! test's output. Nothing is pinned here: the tests that hold a mend are in the files that follow (`scroll_proof`, `scroll_way_back`, ...)
//! and read the scan through the helpers of this one.

use super::effort_card_frames::bring_to_front;
use super::follow_and_line::{began, hear};
use super::*;
use crate::acp::plan::{Phase, Todo, TodoStatus};
use crate::chat::How;
use crate::chat_ui::scroller::RETAKE;
use crate::probe;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;

/// The time between two frames of a screen of 60 Hz.
pub(super) const FRAME: Duration = Duration::from_micros(16_700);
/// The frames that are drawn after the event: 36 of them are 600 ms.
pub(super) const FRAMES: usize = 36;

/// What the hand does: a precise delta of a pad (positive takes the reader UP in the Thread, the rows go down) or one notch of a wheel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Wheel {
    Pixels(f32),
    Notch,
}

impl Wheel {
    pub(super) fn label(self) -> String {
        match self {
            Wheel::Pixels(by) => format!("{by}"),
            Wheel::Notch => "notch".to_string(),
        }
    }

    /// What the rows do once the frame that heard this hand has drawn it and the hand stays off the list: a precise hand of up to `RETAKE` points from the exact end leaves the Thread within
    /// `RETAKE` points of its end, and a quarter of a second later the Thread follows its end again, which takes the rows back by what the hand moved
    /// (`MessageScrollerState::relatch`, pinned in `scroller/relatch_tests.rs`). A longer hand leaves the Thread where it was taken, and the rows do nothing more.
    pub(super) fn afterwards(self) -> f32 {
        match self {
            Wheel::Pixels(by) if by > 0.0 && by <= RETAKE => -by,
            _ => 0.0,
        }
    }

    pub(super) fn event(self, at: (f32, f32)) -> gpui_kit::PlatformInput {
        let delta = match self {
            Wheel::Pixels(by) => gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(by))),
            Wheel::Notch => gpui_kit::ScrollDelta::Lines(gpui_kit::point(0.0, 1.0)),
        };
        gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(at.0), px(at.1)),
            delta,
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        })
    }
}

/// The five hands of the scan: four precise deltas and a notch.
pub(super) const HANDS: [Wheel; 5] = [Wheel::Pixels(2.0), Wheel::Pixels(8.0), Wheel::Pixels(40.0), Wheel::Pixels(80.0), Wheel::Notch];

/// Where the reader is when the hand moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Start {
    /// At the exact end: the list follows it.
    End,
    /// This many points above the end, as the rows show it.
    Above(f32),
}

impl Start {
    pub(super) fn label(self) -> String {
        match self {
            Start::End => "end".to_string(),
            Start::Above(by) => format!("{by}"),
        }
    }
}

/// What one frame drew of the list and of what stands over it.
#[derive(Clone, Debug, Default)]
pub(super) struct Snap {
    /// Every row that was drawn (the list builds rows 400 points round its box too): the item, and the top and the bottom of its rows.
    pub rows: Vec<(usize, f32, f32)>,
    /// The items that are ONE row of the list. A longer answer is a row for each block, and what is kept of it is the top of its first block that
    /// was drawn: when the first block is not drawn any more the item has not moved, it is the top of another block now.
    pub single: BTreeSet<usize>,
    /// How far the bottom of the LAST block of an item is below the bottom of the list (negative: above it), for each item whose last block was
    /// drawn: the end of a block is the same block in every frame, wherever the first block that was drawn is.
    pub ends: BTreeMap<usize, f32>,
    /// The box of the list: its top and bottom, its left and its width.
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub width: f32,
    pub up: bool,
    pub follows: bool,
    /// The way back to the latest was drawn in this frame, and what it counts.
    pub pill: bool,
    /// The card that sticks to the top: its top and its height.
    pub sticky: Option<(f32, f32)>,
    /// The line that says New: its top.
    pub line: Option<f32>,
    /// The room that the frame meant to leave under the end of the conversation.
    pub room: f32,
}

impl Snap {
    /// The rows that reach into the box of the list.
    pub(super) fn seen(&self) -> impl Iterator<Item = &(usize, f32, f32)> + '_ {
        self.rows.iter().filter(|(_, top, bottom)| *bottom > self.top + 1.0 && *top < self.bottom)
    }

    /// The top of the row of the item, as this frame drew it.
    pub(super) fn top_of(&self, item: usize) -> Option<f32> {
        self.rows.iter().find(|(at, ..)| *at == item).map(|(_, top, _)| *top)
    }

    /// How far the list went from this frame to `next`.
    pub(super) fn step_to(&self, next: &Snap) -> Step {
        let rows: Vec<(usize, f32)> = self
            .rows
            .iter()
            .filter_map(|(item, top, _)| next.top_of(*item).map(|now| (*item, now - top)))
            .collect();
        // What can be believed: a row that is one row of the list has the top that it has, and the end of the last block of an item is where
        // that block ends. An item that is a row for each block has the top of its first block that was drawn, which is another block when the
        // first goes out of the box (and the other way): its top says nothing, and counts only where there is nothing else.
        let alone = |item: &usize| self.single.contains(item) && next.single.contains(item);
        let tops: Vec<(usize, f32)> = rows.iter().filter(|(item, _)| alone(item)).copied().collect();
        let ends: Vec<(usize, f32)> =
            self.ends.iter().filter_map(|(item, gap)| next.ends.get(item).map(|now| (*item, now - gap))).collect();
        let believed: Vec<f32> = tops.iter().chain(&ends).map(|(_, by)| *by).collect();
        let every: Vec<f32> = rows.iter().map(|(_, by)| *by).collect();
        let scroll = mode(if believed.is_empty() { &every } else { &believed });
        let strays = tops.iter().chain(&ends).filter(|(_, by)| (by - scroll.unwrap_or(0.0)).abs() > 1.0).count();
        Step { scroll: scroll.unwrap_or(0.0), common: scroll.is_some().then_some(rows.len().max(ends.len())), reliable: !believed.is_empty(), strays, rows }
    }
}

/// How far the list went in a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Step {
    /// The move that most of the rows that were drawn in both frames made; down is positive (the reader went UP).
    pub scroll: f32,
    /// How many rows were drawn in both frames: none when there was nothing to compare.
    pub common: Option<usize>,
    /// Whether the scroll was read from rows that can be believed (a row that is one row of the list, the end of a block), and not only from
    /// the tops of items that are a row for each block, which say nothing where the first block that was drawn is another one.
    pub reliable: bool,
    /// How many rows that are one row of the list moved otherwise than by `scroll`, by more than a point.
    pub strays: usize,
    /// Each row that was drawn in both frames, and what it moved.
    pub rows: Vec<(usize, f32)>,
}

/// The move that most of `moves` made, to a quarter of a point: the mean of the moves in that bin. A tie goes to the smaller move.
pub(super) fn mode(moves: &[f32]) -> Option<f32> {
    let mut bins: Vec<(i32, Vec<f32>)> = Vec::new();
    for by in moves {
        let bin = (by * 4.0).round() as i32;
        match bins.iter_mut().find(|(at, _)| *at == bin) {
            Some((_, found)) => found.push(*by),
            None => bins.push((bin, vec![*by])),
        }
    }
    let (_, found) = bins.into_iter().max_by_key(|(bin, found)| (found.len(), std::cmp::Reverse(bin.abs())))?;
    Some(found.iter().sum::<f32>() / found.len() as f32)
}

/// A run: the frame before the event and the frames after it (`snaps[1]` is the one that the event is heard in).
pub(super) struct Scan {
    pub snaps: Vec<Snap>,
}

impl Scan {
    /// How the list went in the `k`th frame after the event (1 is the frame that hears it).
    pub(super) fn step(&self, k: usize) -> Step {
        self.snaps[k - 1].step_to(&self.snaps[k])
    }

    pub(super) fn steps(&self) -> Vec<Step> {
        (1..self.snaps.len()).map(|k| self.step(k)).collect()
    }

    /// How far the list went in the frame that heard the event.
    pub(super) fn moved_in_the_frame(&self) -> f32 {
        self.step(1).scroll
    }

    /// How far it went from the third frame on: what moved after the event had been heard and the frame after it had drawn it.
    pub(super) fn moved_afterwards(&self) -> f32 {
        self.steps().iter().skip(2).map(|step| step.scroll).sum()
    }

    pub(super) fn total(&self) -> f32 {
        self.steps().iter().map(|step| step.scroll).sum()
    }

    /// The move of the frame that moved most, with its sign.
    pub(super) fn largest(&self) -> f32 {
        self.steps().iter().map(|step| step.scroll).fold(0.0, |most, by| if by.abs() > most.abs() { by } else { most })
    }

    /// Whether every frame of the run was read from rows that can be believed.
    pub(super) fn reliable(&self) -> bool {
        self.steps().iter().all(|step| step.reliable)
    }

    pub(super) fn strays(&self) -> usize {
        self.steps().iter().map(|step| step.strays).max().unwrap_or(0)
    }

    /// The first frame after the event that drew the way back to the latest: none when no frame did.
    pub(super) fn pill_from(&self) -> Option<usize> {
        self.snaps.iter().skip(1).position(|snap| snap.pill).map(|at| at + 1)
    }

    pub(super) fn first(&self) -> &Snap {
        &self.snaps[1]
    }
}

/// A window of the Thread, drawn by hand at the clock that a test steps.
pub(super) struct Opened {
    pub handle: AnyWindowHandle,
    pub terminal: Entity<Terminal>,
    pub view: Entity<ChatView>,
    _clock: crate::widgets::TestStepClockGuard,
    _guard: WindowGuard,
}

impl Opened {
    /// What the last frame drew, read without drawing one.
    pub(super) fn read(&self, cx: &mut TestAppContext) -> Snap {
        cx.update(|cx| snap(&self.view, cx))
    }

    /// A frame of the window, with the clock where it is.
    pub(super) fn draw(&self, cx: &mut TestAppContext) -> Snap {
        cx.update_window(self.handle, |_, window, cx| {
            self.view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
        self.read(cx)
    }

    /// The clocks of the window go on by `by`, and the tasks that were waiting for it run.
    pub(super) fn pass(&self, cx: &mut TestAppContext, by: Duration) {
        crate::widgets::advance_clock(by);
        cx.executor().advance_clock(by);
        cx.run_until_parked();
    }

    /// One frame of a screen: the clocks go on by a frame, and the window draws.
    pub(super) fn frame(&self, cx: &mut TestAppContext) -> Snap {
        self.pass(cx, FRAME);
        self.draw(cx)
    }

    /// `ms` of the clock in frames of 50 ms, the last one drawn: what eases in has come, and what waits for a moment has had it.
    pub(super) fn settle(&self, cx: &mut TestAppContext, ms: u64) -> Snap {
        let mut last = self.draw(cx);
        for _ in 0..ms.div_ceil(50) {
            self.pass(cx, Duration::from_millis(50));
            last = self.draw(cx);
        }
        last
    }

    /// The hand moves the list once, at the middle of its box. Nothing is drawn.
    pub(super) fn wheel(&self, cx: &mut TestAppContext, hand: Wheel) {
        let at = self.read(cx);
        let at = (at.left + at.width / 2.0, at.top + (at.bottom - at.top) / 2.0);
        cx.update_window(self.handle, |_, window, cx| window.dispatch_event(hand.event(at), cx)).expect("the window is open");
    }

    /// The reader is at the exact end, and what that takes to come to rest has come.
    pub(super) fn to_the_end(&self, cx: &mut TestAppContext) {
        cx.update(|cx| self.view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx))));
        self.settle(cx, 600);
    }

    /// The reader is `pts` above the end, as the rows show it: small turns of a pad until he is, and the rest comes. How far he got: less than
    /// `pts` where the Thread has no more to scroll.
    pub(super) fn up_by(&self, cx: &mut TestAppContext, pts: f32) -> f32 {
        let mut gone = 0.0;
        let mut last = self.draw(cx);
        for _ in 0..400 {
            if gone >= pts {
                break;
            }
            self.wheel(cx, Wheel::Pixels(10.0));
            let now = self.frame(cx);
            gone += last.step_to(&now).scroll;
            last = now;
        }
        self.settle(cx, 600);
        gone
    }

    /// The reader is where `start` says, and at rest: how far above the end he is.
    pub(super) fn put(&self, cx: &mut TestAppContext, start: Start) -> f32 {
        self.to_the_end(cx);
        match start {
            Start::End => 0.0,
            Start::Above(pts) => self.up_by(cx, pts),
        }
    }

    /// The hand moves the list once, and the window draws `FRAMES` frames after it.
    pub(super) fn scan(&self, cx: &mut TestAppContext, hand: Wheel) -> Scan {
        let mut snaps = vec![self.draw(cx)];
        self.wheel(cx, hand);
        for _ in 0..FRAMES {
            snaps.push(self.frame(cx));
        }
        Scan { snaps }
    }
}

/// The list takes the end to be as far as `points` below it for a reader to be at it, for as long as this is held (`motion::reach_in_test`): the controls that show what a rule of that kind did to the rows.
pub(super) struct Reach;

impl Reach {
    pub(super) fn of(points: f32) -> Self {
        crate::chat_ui::motion::reach_in_test(Some(points));
        Self
    }
}

impl Drop for Reach {
    fn drop(&mut self) {
        crate::chat_ui::motion::reach_in_test(None);
    }
}

/// What the last frame drew.
pub(super) fn snap(view: &Entity<ChatView>, cx: &App) -> Snap {
    let this = view.read(cx);
    let (left, top, width, height) = probe::drawn_of("chat-transcript").map(|(x, y, w, h, ..)| (x, y, w, h)).expect("the transcript is drawn");
    let list = this.list.read(cx);
    let spans = this.spans.borrow();
    Snap {
        ends: spans.rows().iter().filter_map(|(item, ..)| spans.end_gap(*item).map(|gap| (*item, gap))).collect(),
        rows: spans.rows().to_vec(),
        single: this.rows.iter().filter(|entry| entry.parts_len == 1).map(|entry| entry.ix).collect(),
        top,
        bottom: top + height,
        left,
        width,
        up: list.is_scrolled_up(),
        follows: list.is_following_tail(),
        pill: probe::drawn_of("chat-latest").is_some(),
        sticky: probe::drawn_of("chat-sticky-prompt").map(|(_, y, _, h, ..)| (y, h)),
        line: probe::drawn_of("chat-new-line").map(|(_, y, ..)| y),
        room: this.rest.marks.room_laid(),
    }
}

/// What a scene tells the window, and how.
pub(super) struct Scene {
    pub name: &'static str,
    /// What the conversation was when the window opened.
    pub history: Vec<Event>,
    /// What came after the window was open: the Thread that a reader finds when he comes back.
    pub later: Vec<Event>,
    /// The window is in front before `later` is told: it is seen as it comes and no line says New.
    pub front: bool,
    /// The strip of the find is open.
    pub find: bool,
}

impl Scene {
    pub(super) fn open(&self, cx: &mut TestAppContext, pane: (f32, f32)) -> Opened {
        self.open_as(cx, pane, false)
    }

    /// `open`, with the work of a turn set as a person's Thread has it (`Calls::Grouped`): a run of calls is one closed line, where a test's Thread has a row for each call.
    pub(super) fn open_grouped(&self, cx: &mut TestAppContext, pane: (f32, f32)) -> Opened {
        self.open_as(cx, pane, true)
    }

    fn open_as(&self, cx: &mut TestAppContext, (width, height): (f32, f32), grouped: bool) -> Opened {
        let clock = crate::widgets::step_clock_in_test();
        let (guard, handle, terminal, view) =
            if grouped { grouped_window(cx, true, self.history.clone()) } else { chat_window(cx, true, self.history.clone()) };
        let opened = Opened { handle, terminal, view, _clock: clock, _guard: guard };
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(height)));
            window.bounds_changed(cx);
        })
        .expect("the window is open");
        opened.settle(cx, 300);
        if self.front {
            bring_to_front(cx, handle);
        }
        if !self.later.is_empty() {
            hear(cx, handle, &opened.terminal, &opened.view, self.later.clone());
            opened.settle(cx, 1500);
        }
        if self.find {
            cx.update_window(handle, |_, window, cx| opened.view.update(cx, |view, cx| view.open_find(window, cx))).expect("the window is open");
            opened.settle(cx, 400);
        }
        opened.to_the_end(cx);
        opened
    }
}

// ---- the stand-in conversations ---------------------------------------------------------------------------------------------------------

pub(super) fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

pub(super) fn said(text: String, fresh: bool) -> Event {
    Event::Said { text, fresh }
}

pub(super) fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 7 }
}

/// `count` paragraphs of `words` words: more than 1,200 bytes is a row for each block.
pub(super) fn answer(count: usize, words: usize) -> String {
    (0..count).map(|n| format!("Paragraph {n}: {}", "word ".repeat(words))).collect::<Vec<_>>().join("\n\n")
}

/// `count` turns that are over, each of a question, a short answer and its footer.
pub(super) fn finished(count: usize) -> Vec<Event> {
    let mut told = Vec::new();
    for n in 0..count {
        told.push(user(&format!("Question {n}")));
        told.push(Event::Started);
        told.push(said(format!("Answer {n}: {}", "word ".repeat(30)), true));
        told.push(done());
    }
    told
}

/// The turn of the owner's recording: a question, a thought that is folded when the turn is over, an answer of `paragraphs` paragraphs and
/// the footer.
fn recording(paragraphs: usize, words: usize) -> Vec<Event> {
    vec![
        Event::Thought { text: "Looking at how the list is set at the end first.\n\nThe room under the last row is held while a turn is at work.".into() },
        said(answer(paragraphs, words), true),
        done(),
    ]
}

/// The Thread of the recording: earlier turns, then its turn. `front` says the window was in front when the turn came, so that nothing is new.
fn the_recording(name: &'static str, paragraphs: usize, words: usize, front: bool) -> Scene {
    // The question was asked before the person left: his own words are read, and what the agent did since is news (a line says New over it, where
    // the window is not in front).
    let mut history = finished(3);
    history.push(user("Why does the list jump when I scroll up from the end?"));
    history.push(Event::Started);
    Scene { name, history, later: recording(paragraphs, words), front, find: false }
}

/// Tool rows after a question and a thought that is still open (the turn is at work, and the thought is the last item).
fn tools_and_a_thought() -> Scene {
    let mut later = vec![user("Look at the list and fix it"), Event::Started];
    for n in 0..8 {
        later.push(began(&format!("t{n}"), &format!("cargo test case_{n}"), "execute"));
        later.push(Event::ToolEnded { id: format!("t{n}"), title: format!("cargo test case_{n}"), ok: true, details: Vec::new(), stopped: false });
    }
    later.push(Event::Thought { text: "The rows above are done. Now I look at the room under the last row.".into() });
    Scene { name: "tools_thought", history: finished(4), later, front: true, find: false }
}

/// A turn at work: the question, the start, and the first paragraphs of the answer; no footer.
fn at_work() -> Scene {
    let later = vec![user("Tell me what you find"), Event::Started, Event::Working { doing: None, secs: 12 }, said(answer(3, 60), true)];
    Scene { name: "at_work", history: finished(6), later, front: true, find: false }
}

/// A Thread that is shorter than the pane: nothing of it can be scrolled.
fn short() -> Scene {
    Scene { name: "short", history: finished(1), later: Vec::new(), front: true, find: false }
}

fn with_todos() -> Scene {
    let todo = |content: &str, status| Todo { content: content.into(), status, notes: Vec::new(), blocker: None, details: None };
    let tasks = vec![todo("Split the lexer", TodoStatus::InProgress), todo("Add the tests", TodoStatus::Pending)];
    let mut scene = the_recording("todos", 7, 60, true);
    scene.later.push(Event::Todos { phases: vec![Phase { name: "Parser".into(), tasks }] });
    scene
}

fn with_find() -> Scene {
    Scene { find: true, ..the_recording("find", 7, 60, true) }
}

// ---- the table -----------------------------------------------------------------------------------------------------------------------------

/// The one line of a run: the scene and its pane, where the reader was, the hand, how the list went (the frame that heard the event, the
/// largest frame, all of them, and what moved after the event had ended), the most strays of a frame, the frame that drew the way back to the
/// latest, and what stood over the first frame (the sticky card, the line that says New).
fn line(scene: &str, pane: (f32, f32), (start, above): (Start, f32), hand: Wheel, scan: &Scan) -> String {
    let first = scan.step(1);
    let moved = match first.common {
        Some(_) => format!("{:.1}{}", first.scroll, if first.reliable { "" } else { "?" }),
        None => "n/a".to_string(),
    };
    // A number that was read from the tops of items that are a row for each block alone is a guess, and says so.
    let guess = if scan.reliable() { "" } else { "?" };
    format!(
        "{scene}\t{}x{}\t{}\t{above:.0}\t{}\t{moved}\t{:.1}{guess}\t{:.1}{guess}\t{:.1}{guess}\t{}\t{}\t{}\t{}\t{}\t{:.0}\t{}",
        pane.0,
        pane.1,
        start.label(),
        hand.label(),
        scan.largest(),
        scan.total(),
        scan.moved_afterwards(),
        scan.strays(),
        scan.pill_from().map_or("-".to_string(), |at| at.to_string()),
        if scan.first().sticky.is_some() { "yes" } else { "no" },
        if scan.first().line.is_some() { "yes" } else { "no" },
        if scan.first().up { "up" } else { "end" },
        scan.snaps[0].room,
        if scan.snaps[0].follows { "follows" } else { "-" },
    )
}

/// Where a run is written, when the environment says.
pub(super) fn record(row: &str) {
    eprintln!("{row}");
    if let Some(path) = std::env::var_os("CURSIO_SCAN_TSV") {
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("the table can be written");
        writeln!(file, "{row}").expect("the table can be written");
    }
}

/// Every hand from every start, in one window of the scene and one size of pane. A run puts the reader back where it wants him first.
fn table(scene: &Scene, pane: (f32, f32), starts: &[Start], cx: &mut TestAppContext) {
    let opened = scene.open(cx, pane);
    let rest = opened.read(cx);
    assert!(rest.seen().count() > 0, "{}: rows are drawn at {pane:?}", scene.name);
    for start in starts {
        for hand in HANDS {
            let above = opened.put(cx, *start);
            let scan = opened.scan(cx, hand);
            record(&line(scene.name, pane, (*start, above), hand, &scan));
        }
    }
}

pub(super) const BIG: (f32, f32) = (840.0, 700.0);
pub(super) const SMALL: (f32, f32) = (410.0, 600.0);
const STARTS: [Start; 3] = [Start::End, Start::Above(60.0), Start::Above(300.0)];

#[gpui_kit::test]
fn scan_the_recording_with_a_long_answer_and_the_line_that_says_new(cx: &mut TestAppContext) {
    table(&the_recording("rec_long_new", 7, 60, false), BIG, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_the_recording_with_a_long_answer(cx: &mut TestAppContext) {
    table(&the_recording("rec_long", 7, 60, true), BIG, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_the_recording_with_a_short_answer_and_the_line_that_says_new(cx: &mut TestAppContext) {
    table(&the_recording("rec_short_new", 3, 30, false), BIG, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_the_recording_with_a_short_answer(cx: &mut TestAppContext) {
    table(&the_recording("rec_short", 3, 30, true), BIG, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_a_run_of_tool_rows_and_an_open_thought(cx: &mut TestAppContext) {
    table(&tools_and_a_thought(), BIG, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_a_turn_at_work(cx: &mut TestAppContext) {
    table(&at_work(), BIG, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_a_thread_that_is_shorter_than_the_pane(cx: &mut TestAppContext) {
    table(&short(), BIG, &[Start::End], cx);
}

#[gpui_kit::test]
fn scan_the_recording_with_the_find_strip_open(cx: &mut TestAppContext) {
    table(&with_find(), BIG, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_the_recording_with_the_drawer_of_to_dos(cx: &mut TestAppContext) {
    table(&with_todos(), BIG, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_the_recording_with_a_long_answer_and_the_line_that_says_new_in_a_narrow_pane(cx: &mut TestAppContext) {
    table(&the_recording("rec_long_new", 7, 60, false), SMALL, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_the_recording_with_a_long_answer_in_a_narrow_pane(cx: &mut TestAppContext) {
    table(&the_recording("rec_long", 7, 60, true), SMALL, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_the_recording_with_a_short_answer_in_a_narrow_pane(cx: &mut TestAppContext) {
    table(&the_recording("rec_short", 3, 30, true), SMALL, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_a_run_of_tool_rows_and_an_open_thought_in_a_narrow_pane(cx: &mut TestAppContext) {
    table(&tools_and_a_thought(), SMALL, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_a_turn_at_work_in_a_narrow_pane(cx: &mut TestAppContext) {
    table(&at_work(), SMALL, &STARTS, cx);
}

#[gpui_kit::test]
fn scan_a_thread_that_is_shorter_than_the_pane_in_a_narrow_pane(cx: &mut TestAppContext) {
    table(&short(), SMALL, &[Start::End], cx);
}

/// The state of the list in a frame, in words: for a person who reads the table and wants to know what stood where.
pub(super) fn describe(before: &Snap, after: &Snap) -> String {
    let mut out = format!(
        "list box {:.0}..{:.0}; before: up={} follows={} pill={} room={:.0} sticky={:?} line={:?}; after: up={} follows={} pill={} room={:.0} sticky={:?} line={:?}\n",
        before.top, before.bottom, before.up, before.follows, before.pill, before.room, before.sticky, before.line, after.up, after.follows, after.pill, after.room, after.sticky, after.line,
    );
    for (item, top, bottom) in &before.rows {
        let now = after.rows.iter().find(|(at, ..)| at == item);
        out.push_str(&format!(
            "  item {item:>3} {} top {top:>7.1} bottom {bottom:>7.1}  ->  {}\n",
            if before.single.contains(item) { "one " } else { "many" },
            now.map_or("not drawn".to_string(), |(_, t, b)| format!("top {t:>7.1} bottom {b:>7.1}  moved {:+.1}", t - top)),
        ));
        if let Some(gap) = before.ends.get(item) {
            out.push_str(&format!("           end of its last block {gap:+.1} from the bottom of the list  ->  {:?}\n", after.ends.get(item)));
        }
    }
    out
}

/// A scene by the name that its rows have in the table.
pub(super) fn scene_named(name: &str) -> Scene {
    match name {
        "rec_long" => the_recording("rec_long", 7, 60, true),
        "rec_long_new" => the_recording("rec_long_new", 7, 60, false),
        "rec_short" => the_recording("rec_short", 3, 30, true),
        "rec_short_new" => the_recording("rec_short_new", 3, 30, false),
        "tools_thought" => tools_and_a_thought(),
        "at_work" => at_work(),
        "short" => short(),
        "todos" => with_todos(),
        "find" => with_find(),
        other => panic!("no scene is called {other}"),
    }
}

/// One run of the scan told in words, frame by frame, for whoever wants to know what moved where: `CURSIO_SCAN_DUMP=scene:pane:start:hand` (the
/// pane is `big` or `small`, the start `end` or the points above it, the hand the points or `notch`), for example `todos:big:60:80`. Nothing is
/// run where the variable is not set.
#[gpui_kit::test]
fn dump_one_run_of_the_scan(cx: &mut TestAppContext) {
    let Some(spec) = std::env::var("CURSIO_SCAN_DUMP").ok() else { return };
    let parts: Vec<&str> = spec.split(':').collect();
    assert_eq!(parts.len(), 4, "CURSIO_SCAN_DUMP is scene:pane:start:hand");
    let pane = if parts[1] == "small" { SMALL } else { BIG };
    let start = parts[2].parse::<f32>().map_or(Start::End, Start::Above);
    let hand = parts[3].parse::<f32>().map_or(Wheel::Notch, Wheel::Pixels);
    let opened = scene_named(parts[0]).open(cx, pane);
    let above = opened.put(cx, start);
    let scan = opened.scan(cx, hand);
    eprintln!("{spec}: {above:.0} above the end; the scroll of each frame: {:?}", scan.steps().iter().map(|step| step.scroll).collect::<Vec<_>>());
    for k in 1..=3 {
        eprintln!("frame {k}:\n{}", describe(&scan.snaps[k - 1], &scan.snaps[k]));
    }
}

// ---- the arithmetic of the scan --------------------------------------------------------------------------------------------------------------

#[test]
fn the_scroll_of_a_frame_is_the_move_that_most_rows_made() {
    assert_eq!(mode(&[]), None);
    assert_eq!(mode(&[2.0]), Some(2.0));
    assert_eq!(mode(&[40.0, 40.0, 0.0]), Some(40.0));
    // A row that moved otherwise (one that is another block now) does not decide it.
    let by = mode(&[10.0, 10.1, 10.0, -140.0]).expect("a move");
    assert!((by - 10.033).abs() < 0.01, "the mean of the bin: {by}");
    // Two moves that are as many as each other: the smaller one is the scroll.
    assert_eq!(mode(&[0.0, 0.0, 40.0, 40.0]), Some(0.0));
}

fn snap_of(rows: &[(usize, f32, f32)], single: &[usize]) -> Snap {
    Snap { rows: rows.to_vec(), single: single.iter().copied().collect(), top: 0.0, bottom: 500.0, ..Snap::default() }
}

#[test]
fn a_step_reads_the_scroll_and_the_strays_from_the_rows_that_two_frames_share() {
    let before = snap_of(&[(1, 0.0, 50.0), (2, 60.0, 90.0), (3, 100.0, 140.0), (4, 150.0, 400.0)], &[1, 2, 3]);
    let after = snap_of(&[(1, 8.0, 58.0), (2, 68.0, 98.0), (3, 130.0, 170.0), (4, 158.0, 408.0), (5, 420.0, 470.0)], &[1, 2, 3, 5]);
    let step = before.step_to(&after);
    assert_eq!(step.scroll, 8.0, "three rows of the four moved by 8");
    assert_eq!(step.common, Some(4), "item 5 was not drawn before");
    assert_eq!(step.strays, 1, "the row of item 3 moved by 30; item 4 is a block of a longer answer and is not asked");
    assert_eq!(before.step_to(&snap_of(&[(9, 0.0, 10.0)], &[9])).common, None, "no row in common, nothing to say");
    assert!(step.reliable, "rows that are one row of the list were there");
    let guess = snap_of(&[(4, 150.0, 400.0)], &[]).step_to(&snap_of(&[(4, 120.0, 400.0)], &[]));
    assert_eq!((guess.scroll, guess.reliable), (-30.0, false), "an item that is a row for each block is a guess when it is all there is");
}

#[test]
fn the_scan_reads_the_frames_of_a_run() {
    let at = |down: f32| snap_of(&[(1, down, 50.0 + down), (2, 60.0 + down, 90.0 + down)], &[1, 2]);
    let scan = Scan { snaps: vec![at(0.0), at(40.0), at(42.0), at(42.0), at(46.0)] };
    assert_eq!(scan.moved_in_the_frame(), 40.0);
    assert_eq!(scan.moved_afterwards(), 4.0, "from the third frame on: 0 and 4");
    assert_eq!(scan.total(), 46.0);
    assert_eq!(scan.largest(), 40.0);
    assert_eq!(scan.strays(), 0);
    assert_eq!(scan.pill_from(), None);
}
