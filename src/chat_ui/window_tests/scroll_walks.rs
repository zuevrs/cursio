//! Does the Thread's list hold still under a hand that moves it by little, in a Thread that is LONG and of many kinds of rows (`fix470`)? The scan
//! (`scroll_scan`) reads one event and the 600 ms after it in short Threads. A walk is the other thing: a hand that goes on for hundreds of frames over about
//! four hundred rows (answers cut into a row for each block, runs of work that are open or shut, a diff, a table, code, a diagram, a thought, a message with a picture, the
//! line of a turn at work), and in every frame the walk reads where the list keeps each row from the one at its top down (`MessageScrollerState::row_span`), which is
//! where the rows are painted, and says whether the rows that are in sight moved by what the hand gave and by no more.
//!
//! A frame is a JUMP when a row in sight moved by more than the hand allowed by more than `JUMP` points. What the hand allowed is a band: from nothing to what it
//! gave (a pad gives its delta in the frame that hears it, so a frame that moves less is a stop, which is no jump, and one that moves more or the other way is). For
//! a mouse wheel the band is what the glide still owes (`Walk::owed`). The rows that stand still while the hand stands still (an answer streams below the reader, a row
//! above the view changes its height) have the band of nothing. A change of the pane's width eases the rows that wrap again by design, so the walk that changes it
//! asks only that the row at the top held its place (`Rules::top_only`).
//!
//! The numbers of a walk are one line of a table: they go to the output and, as the scan's do, to the file that `CURSIO_SCAN_TSV` names. A walk that is green is
//! pinned at no jump; one that is red is measured and says its number. `CURSIO_WALKS_STALE=1` runs every walk with the rows over the top left as the list measured them
//! (`scroller::leave_stale`), which is what the list did before it kept them fresh: the table of that run is where the walks are red, and the pins say so.
//!
//! The slow hand is eight points a frame; the swipes (`g_swipe_*`) are a trackpad flicked, 64 and 192 points a frame, which is a few rows in each. They are given a Thread
//! whose runs were opened long ago and one whose runs were opened a moment before the reader came: a row of such a run that the list lays out only for its overdraw is drawn
//! as it is now and plays nothing (`motion::Disclosures::look`, `out_of_sight`), so zero is pinned for both.
//!
//! The walks that need more than the Thread of `thread_of_turns` are in the files under this one: the record's kind of row (`kind`), a block of code that gains rows over the
//! view (`code_more`), the rows that stream or have streamed and the turn that ends in the reader's sight (`streams`), when the list measures a row again (`measures`),
//! the controls that show what the walks are for (`swipe_control`), and the thumb of the scrollbar that stands beside them (`thumb`). The same walks in a Thread that is longer than the
//! rows the list is built from, and what happens under a reader of such a Thread when a question is asked over the field, are in `windowed`.

mod code_more;
mod kind;
mod measures;
mod streams;
mod swipe_control;
mod thumb;
mod windowed;

use super::follow_and_line::{began, hear};
use super::scroll_scan::*;
use super::thought_line::ended;
use super::*;
use crate::chat::How;
use crate::chat_ui::scroll_jumps;

/// What a pad gives in one event of a slow hand: 8 points sixty times a second.
const PAD: f32 = 8.0;

/// A frame is a jump when a row that is in sight moved by more than the hand allowed, by this many points.
const JUMP: f32 = 1.5;

/// How many turns the Thread has: with the rows of each, a little over four hundred rows in a pane of `BIG`.
const TURNS: usize = 34;

thread_local! {
    /// How many turns `thread_of_turns` tells while a `Longer` is held.
    static TURNS_NOW: std::cell::Cell<usize> = const { std::cell::Cell::new(TURNS) };
}

/// How many turns the Thread of the walk has now.
fn turns() -> usize {
    TURNS_NOW.with(std::cell::Cell::get)
}

/// The Thread of the walks has this many turns for as long as this is held: more than `chat_msgs::FIRST` items is a Thread that the list is built from the last of, with the line that
/// offers the earlier ones over its first row (`windowed`).
struct Longer;

impl Longer {
    fn of(turns: usize) -> Longer {
        TURNS_NOW.with(|now| now.set(turns));
        Longer
    }
}

impl Drop for Longer {
    fn drop(&mut self) {
        TURNS_NOW.with(|now| now.set(TURNS));
    }
}

/// The turn whose run of work has a picture in it that is written late (`a_picture_that_comes_late`): the third from the last, and in a longer Thread three quarters of the way through it,
/// so that a reader can stand well under it with a good deal of the Thread still below him.
fn late() -> usize {
    if turns() > TURNS { turns() * 3 / 4 } else { turns() - 3 }
}

// ---- the Thread ------------------------------------------------------------------------------------------------------------------------------

const TABLE: &str = "| name | kind | size |\n|---|---|---|\n| alpha | list | 12 |\n| beta | map | 48 |\n| gamma | set | 7 |\n| delta | queue | 31 |";

const DIAGRAM: &str = "```mermaid\ngraph TD\n  A[Start] --> B{Done?}\n  B -->|yes| C[Ship]\n  B -->|no| A\n```";

/// A block of code of `lines` lines in the middle, more than the block shows at first where it is long.
fn code(lines: usize) -> String {
    let body: String = (0..lines).map(|n| format!("    let step_{n} = rows.iter().filter(|row| row.height > {n}.0).count();\n")).collect();
    format!("```rust\nfn walk(rows: &[Row]) -> usize {{\n{body}    rows.len()\n}}\n```")
}

/// A paragraph of an answer, no two alike, of thirty-six to sixty-five words: two to five lines in a pane of `BIG`.
fn paragraph(turn: usize, n: usize) -> String {
    let words = 36 + (turn * 13 + n * 7) % 30;
    let said: Vec<String> = (0..words).map(|word| format!("word{}", (turn * 7 + n * 3 + word) % 97)).collect();
    format!("Paragraph {n} of answer {turn}: {}", said.join(" "))
}

/// The answer of a turn, of one of five shapes: prose, a table, code, a diagram, headings and lists. Each is more than 1,200 bytes, so each is a row for each block.
fn answer_of(turn: usize) -> String {
    let p = |n: usize| paragraph(turn, n);
    match turn % 5 {
        0 => (0..9).map(p).collect::<Vec<_>>().join("\n\n"),
        1 => format!("{}\n\n{}\n\n{TABLE}\n\n{}\n\n{}\n\n- {}\n- {}\n- {}\n\n{}", p(0), p(1), p(2), p(3), p(4), p(5), p(6), p(7)),
        2 => format!("{}\n\n{}\n\n{}\n\n{}\n\n{}\n\n{}\n\n{}", p(0), p(1), code(9), p(2), code(60), p(3), p(4)),
        3 => format!("{}\n\n{}\n\n{}\n\n{DIAGRAM}\n\n{}\n\n{}\n\n{}", p(0), p(1), p(2), p(3), p(4), p(5)),
        _ => format!("## Plan {turn}\n\n- {}\n- {}\n- {}\n\n## Result\n\n{}\n\n{}\n\n{}\n\n{}", p(0), p(1), p(2), p(3), p(4), p(5), p(6)),
    }
}

/// A command that ran and printed `printed` lines.
fn command(id: &str, line: &str, printed: usize) -> Vec<Event> {
    let details = (0..printed).map(|n| Detail::Output(format!("line {n} of what {line} printed, with a few more words after it"))).collect();
    vec![began(id, line, "execute"), Event::ToolEnded { id: id.into(), title: line.into(), ok: true, details, stopped: false }]
}

fn reading(id: &str, path: &str) -> Vec<Event> {
    let title = format!("Read {path}");
    vec![began(id, &title, "read"), ended(id, &title)]
}

/// An edit with a diff in it.
fn editing(id: &str, path: &str) -> Vec<Event> {
    let title = format!("Edit {path}");
    let details = vec![
        Detail::File(path.into()),
        Detail::Same("fn rows(&self) -> usize {".into()),
        Detail::Removed("    self.items.len()".into()),
        Detail::Added("    self.items.len() + self.blocks".into()),
        Detail::Same("}".into()),
    ];
    vec![began(id, &title, "edit"), Event::ToolEnded { id: id.into(), title, ok: true, details, stopped: false }]
}

/// Where the picture of the turn `late()` is written, once the walk that wants it written late writes it.
fn late_picture() -> PathBuf {
    crate::testkit::scratch::dir("scroll-walks").join("late.png")
}

/// A call of a server's tool whose output is a picture at `late_picture`.
fn shot(id: &str) -> Vec<Event> {
    let title = "mcp__cursio__screen_screenshot";
    let line = Detail::Output(format!("![image]({})", crate::testkit::file_address(&late_picture())));
    vec![
        Event::ToolBegan { id: id.into(), title: title.into(), kind: "other".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: vec![Detail::Output("window 12, 720x450".into()), line], stopped: false },
    ]
}

/// A real PNG of this size, in a folder of this run's own, and its path.
fn picture_file(name: &str, width: u32, height: u32) -> PathBuf {
    let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
    let path = crate::testkit::scratch::dir("scroll-walks").join(name);
    std::fs::write(&path, crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap()).unwrap();
    path
}

/// One turn: his question (with a picture in every fourth), a thought, the work (three commands, or two reads and an edit, or none), the answer and the line that ends it.
fn one_turn(n: usize, picture: &Path) -> Vec<Event> {
    let files = if n.is_multiple_of(4) { vec![picture.to_string_lossy().into_owned()] } else { Vec::new() };
    let question = format!("Question {n}: why does the list hold row {n} the way it does when the rows above it change?");
    let mut told = vec![Event::User { text: question, queued: false, files }, Event::Started];
    told.push(Event::Thought {
        text: format!("**Reading how row {n} is held**\n\nI should look at how a row keeps its height when it leaves the view, and what the list does with it when the reader comes back."),
    });
    let id = |k: usize| format!("t{n}-{k}");
    match n % 3 {
        0 => (0..3).for_each(|k| told.extend(command(&id(k), &format!("cargo test case_{n}_{k}"), 4 + 8 * k))),
        1 => {
            told.extend(reading(&id(0), "src/list.rs"));
            told.extend(editing(&id(1), "src/list.rs"));
            told.extend(reading(&id(2), "src/rows.rs"));
        }
        _ => {}
    }
    if n == late() {
        told.extend(shot(&id(9)));
    }
    told.push(said(answer_of(n), true));
    told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 7 });
    if n % 3 == 1 {
        told.push(Event::Checkpoint { turn: n as u32 + 1, scope: "chat".into(), root: "/nowhere/project".into(), files: 1 });
    }
    told
}

fn thread_of_turns() -> Vec<Event> {
    let picture = picture_file("shot.png", 300, 180);
    (0..turns()).flat_map(|n| one_turn(n, &picture)).collect()
}

/// A turn at work, which an answer streams into.
fn at_work() -> Vec<Event> {
    vec![user("Now go through the rest of the rows"), Event::Started, Event::Working { doing: None, secs: 2 }, said(answer(2, 40), true)]
}

/// The Thread as a person has it (the work of a turn is one line), at the end, with two runs in four open so that rows of work are among the rows that are walked.
pub(super) fn open_the_thread(cx: &mut TestAppContext, pane: (f32, f32), later: Vec<Event>) -> Opened {
    open_the_thread_after(cx, pane, later, 400)
}

/// The same, with the runs opened `quiet_ms` before the reader is at the end. A disclosure that changed less than `STALE` (two seconds) before it is first drawn in sight plays the change, and
/// one that is laid out only for the list's overdraw does not (`motion::Disclosures::look`): the walks that cross such rows are given both a Thread opened a moment ago and one that was
/// opened long ago.
fn open_the_thread_after(cx: &mut TestAppContext, pane: (f32, f32), later: Vec<Event>, quiet_ms: u64) -> Opened {
    open_history(cx, pane, thread_of_turns(), later, quiet_ms)
}

/// `open_the_thread_after`, for a Thread of the walk's own making (the files under this one make theirs).
fn open_history(cx: &mut TestAppContext, pane: (f32, f32), history: Vec<Event>, later: Vec<Event>, quiet_ms: u64) -> Opened {
    if std::env::var_os("CURSIO_WALKS_STALE").is_some() {
        super::super::scroller::leave_stale(true);
    }
    let _ = std::fs::remove_file(late_picture());
    let scene = Scene { name: "walks", history, later, front: true, find: false };
    let opened = with_test_calls(Calls::Grouped, || scene.open(cx, pane));
    if turns() != TURNS {
        let from = cx.update(|cx| opened.view.read(cx).from);
        assert!(from > 0, "a Thread of {} turns is built from a window of its last items, and not whole: it is built from item {from}", turns());
    }
    cx.update(|cx| {
        opened.view.update(cx, |view, cx| {
            let runs: Vec<(usize, usize)> = view
                .slots
                .iter()
                .enumerate()
                .filter_map(|(at, slot)| match slot.shown {
                    Shown::Run(count) => Some((at, count)),
                    _ => None,
                })
                .collect();
            let late = view.terminal.read(cx).chat().and_then(|log| log.items.iter().position(|item| matches!(item, Item::Tool(tool) if tool.title.contains("screen_screenshot"))));
            for (n, (first, count)) in runs.into_iter().enumerate() {
                if n % 4 == 1 || n % 4 == 2 || late.is_some_and(|at| first <= at && at < first + count) {
                    view.toggle_fold(first, count, cx);
                }
            }
        });
    });
    opened.settle(cx, quiet_ms);
    opened.to_the_end(cx);
    opened
}

// ---- the hand ----------------------------------------------------------------------------------------------------------------------------------

fn pad(by: f32) -> gpui_kit::ScrollDelta {
    gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(by)))
}

/// A turn of a wheel by `by` lines: positive takes the reader up.
fn notch(by: f32) -> gpui_kit::ScrollDelta {
    gpui_kit::ScrollDelta::Lines(gpui_kit::point(0.0, by))
}

/// The hand moves the list once, at the middle of its box. Nothing is drawn.
fn send(opened: &Opened, cx: &mut TestAppContext, delta: gpui_kit::ScrollDelta) {
    let at = opened.read(cx);
    let position = gpui_kit::point(px(at.left + at.width / 2.0), px(at.top + (at.bottom - at.top) / 2.0));
    let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position,
        delta,
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    cx.update_window(opened.handle, |_, window, cx| window.dispatch_event(event, cx)).expect("the window is open");
}

/// The pane gets `(width, height)`, and nothing is drawn.
fn resize(opened: &Opened, cx: &mut TestAppContext, (width, height): (f32, f32)) {
    cx.update_window(opened.handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
}

/// The window told that it is in front (a script's `active yes`), and told nothing again when the walk ends, well or not.
pub(super) struct Front;

impl Front {
    pub(super) fn told() -> Front {
        crate::notify::pretend_active(Some(true));
        Front
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

// ---- what a frame drew ---------------------------------------------------------------------------------------------------------------------

/// A row of the list where the list keeps it: the item and the block of it, and from what height to what.
#[derive(Clone, Copy, Debug)]
struct Placed {
    key: (usize, usize),
    top: f32,
    bottom: f32,
    /// The block is the last one of its item.
    last: bool,
}

/// What a frame drew: as the paint's own record says (`Snap`), and every row from the one at the top of the list down as the list keeps it.
struct Look {
    snap: Snap,
    rows: Vec<Placed>,
    /// Where the list stands, in points from the start of its rows: it changes when a row over the one at the top changes its height, though nothing in sight moves.
    offset: f32,
    /// How tall the rows are in all, as the list keeps them.
    extent: f32,
    /// The row at the top of the list and how far into it the list stands, and the heights that the list keeps of the six rows over it, the nearest first.
    anchor: (usize, f32),
    kept: Vec<f32>,
}

impl Look {
    /// Whether the row reaches into the box of the list.
    fn sighted(&self, row: &Placed) -> bool {
        row.bottom > self.snap.top + 1.0 && row.top < self.snap.bottom
    }
}

/// Whether a look reads the heights that the list keeps of the rows over its top (`CURSIO_WALKS_KEPT=1`). The list does not tell them for a row over the one in view, so they are read by
/// putting the list on each of the rows and back, which clears what the list may have pending for its place (a row that was measured again, a change of width) and stops it following
/// its end: a walk that asks for them is no longer the walk of the list as it is, and the numbers of such a run are for finding a cause and never for a pin.
fn kept_wanted() -> bool {
    static WANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WANTED.get_or_init(|| std::env::var_os("CURSIO_WALKS_KEPT").is_some())
}

fn look(opened: &Opened, cx: &mut TestAppContext) -> Look {
    cx.update(|cx| {
        let drawn = snap(&opened.view, cx);
        let this = opened.view.read(cx);
        let list = this.list.read(cx);
        let lead = usize::from(this.from > 0);
        let at = list.logical_scroll_top();
        let mut rows = Vec::new();
        for row in at.item_ix..list.item_count() {
            let Some((top, bottom)) = list.row_span(row) else { break };
            let entry = row.checked_sub(lead).and_then(|ix| this.rows.get(ix));
            let key = entry.map_or((usize::MAX, row), |entry| (entry.ix, entry.part));
            rows.push(Placed { key, top, bottom, last: entry.is_some_and(|entry| entry.part + 1 == entry.parts_len) });
            if top > drawn.bottom + 1.0 {
                break;
            }
        }
        let kept = if kept_wanted() { list.kept_above(at.item_ix, 12) } else { Vec::new() };
        Look { snap: drawn, rows, offset: list.place(), extent: list.extent().1, anchor: (at.item_ix, f32::from(at.offset_in_item)), kept }
    })
}

/// How far `by` is beyond the band that the hand allowed: nothing inside it, and the way past the nearer end outside it (negative past the low end).
fn beyond(by: f32, (low, high): (f32, f32)) -> f32 {
    if by > high {
        by - high
    } else if by < low {
        by - low
    } else {
        0.0
    }
}

/// What a frame did to the rows that were in sight.
struct Verdict {
    /// How far most of the rows went (down is positive: the reader went up): none where no row was in sight in both frames.
    scroll: Option<f32>,
    /// The row that went farthest beyond the band, and by how much.
    worst: (f32, (usize, usize)),
    /// The row that was at the top of the list, and by how much it went beyond the band.
    top: (f32, (usize, usize)),
}

fn judge(before: &Look, after: &Look, band: (f32, f32)) -> Verdict {
    let mut moves: Vec<((usize, usize), f32)> = Vec::new();
    for row in &before.rows {
        let Some(now) = after.rows.iter().find(|at| at.key == row.key) else { continue };
        if before.sighted(row) || after.sighted(now) {
            moves.push((row.key, now.top - row.top));
        }
    }
    let by: Vec<f32> = moves.iter().map(|(_, by)| *by).collect();
    let worst = moves.iter().map(|(key, by)| (beyond(*by, band), *key)).max_by(|a, b| a.0.abs().total_cmp(&b.0.abs())).unwrap_or((0.0, (usize::MAX, 0)));
    let top = before
        .rows
        .iter()
        .find(|row| before.sighted(row))
        .and_then(|row| moves.iter().find(|(key, _)| *key == row.key))
        .map_or((0.0, (usize::MAX, 0)), |(key, by)| (beyond(*by, band), *key));
    Verdict { scroll: mode(&by), worst, top }
}

/// What a row is, in words, for the table: the kind of the item, whether it is a line of a run or inside one, and which block of its answer it is.
fn kind_of(view: &Entity<ChatView>, (item, part): (usize, usize), cx: &App) -> String {
    let this = view.read(cx);
    let Some(log) = this.terminal.read(cx).chat() else { return format!("item {item}") };
    let parts = this.rows.iter().filter(|entry| entry.ix == item).count();
    let name = match log.items.get(item) {
        Some(Item::User { files, .. }) if !files.is_empty() => "user+picture".to_string(),
        Some(Item::User { .. }) => "user".to_string(),
        Some(Item::Said(text)) => {
            let shape = if text.contains("```mermaid") {
                "diagram"
            } else if text.contains("|---|") {
                "table"
            } else if text.contains("```") {
                "code"
            } else if text.contains("## ") {
                "list"
            } else {
                "prose"
            };
            format!("answer:{shape}")
        }
        Some(Item::Thought(_)) => "thought".to_string(),
        Some(Item::Tool(tool)) => format!("tool:{}", tool.kind),
        Some(Item::Footer { .. }) => "footer".to_string(),
        Some(Item::Checkpoint { .. }) => "checkpoint".to_string(),
        Some(_) => "other".to_string(),
        None => "none".to_string(),
    };
    let name = match this.slots.get(item).map(|slot| &slot.shown) {
        Some(Shown::Run(count)) => format!("run of {count}: {name}"),
        Some(Shown::Inside(_)) => format!("in a run: {name}"),
        _ => name,
    };
    if parts > 1 { format!("{name} block {}/{parts}", part + 1) } else { name }
}

// ---- a walk ----------------------------------------------------------------------------------------------------------------------------------

/// What a walk asks of the frames.
#[derive(Clone, Copy)]
struct Rules {
    /// What the hand gave and the list has not moved yet is still owed in the next frame (a wheel's glide); a pad's delta is moved in the frame that hears it or never.
    carry: bool,
    /// Only the row at the top is asked to stand where the hand puts it (a change of the pane's width eases the rows below it by design).
    top_only: bool,
}

const PAD_RULES: Rules = Rules { carry: false, top_only: false };

/// What one jump looked like: the frame, what the hand had given and not been paid for, the box of the list, and the rows in sight before the frame and after it.
struct Trace {
    frame: usize,
    owed: (f32, f32),
    view: (f32, f32),
    before: Vec<Placed>,
    after: Vec<Placed>,
    /// Where the list stood before and after (the row at the top, and how far into it), and what it kept of the rows over the top before.
    anchors: ((usize, f32), (usize, f32)),
    kept: Vec<f32>,
}

/// The numbers of a walk.
struct Walk {
    name: String,
    pane: (f32, f32),
    rules: Rules,
    frames: usize,
    jumps: usize,
    /// Frames in which no row was in sight in both frames to be judged.
    blind: usize,
    /// The frame (of the walk, from 1) of the first jump.
    first: Option<usize>,
    /// The jump that went farthest beyond the band, with the row at the top of the list and the row that went, both before the frame.
    worst: f32,
    worst_at: Option<((usize, usize), (usize, usize))>,
    /// What the hand gave in all, and how far the list went in all.
    gave: f32,
    moved: f32,
    /// What the hand gave that the list has not moved yet.
    owed: f32,
    /// The farthest that any row went beyond the band in any frame, whether the walk counts it or not.
    farthest: f32,
    /// What the hand gave since the last frame, and the most that the list's place changed in a frame in which the hand gave nothing: how much of a change of a row over the view
    /// the list took up (a walk that changes such a row says that it did).
    frame_gave: f32,
    absorbed: f32,
    /// The first jumps, as they looked.
    traces: Vec<Trace>,
    /// How tall the rows were in the first frame, and how far from that they were at the farthest: what the list took up of rows that changed over the view.
    extent: Option<f32>,
    drift: f32,
    /// The time that the frames took, all of them.
    spent: std::time::Duration,
}

impl Walk {
    fn new(name: &str, pane: (f32, f32), rules: Rules) -> Walk {
        Walk { name: name.into(), pane, rules, frames: 0, jumps: 0, blind: 0, first: None, worst: 0.0, worst_at: None, gave: 0.0, moved: 0.0, owed: 0.0, farthest: 0.0, frame_gave: 0.0, absorbed: 0.0, traces: Vec::new(), extent: None, drift: 0.0, spent: std::time::Duration::ZERO }
    }

    /// The hand gave `by` since the last frame.
    fn give(&mut self, by: f32) {
        self.gave += by;
        self.owed += by;
        self.frame_gave += by;
    }

    /// One frame drawn after another.
    fn step(&mut self, before: &Look, after: &Look) {
        self.frames += 1;
        let first = *self.extent.get_or_insert(before.extent);
        self.drift = self.drift.max((after.extent - first).abs());
        if std::mem::take(&mut self.frame_gave) == 0.0 {
            self.absorbed = self.absorbed.max((after.offset - before.offset).abs()).max((after.extent - before.extent).abs());
        }
        let band = (self.owed.min(0.0), self.owed.max(0.0));
        let verdict = judge(before, after, band);
        let Some(scroll) = verdict.scroll else {
            self.blind += 1;
            if !self.rules.carry {
                self.owed = 0.0;
            }
            return;
        };
        self.moved += scroll;
        self.farthest = self.farthest.max(verdict.worst.0.abs());
        let (past, row) = if self.rules.top_only { verdict.top } else { verdict.worst };
        if past.abs() > JUMP {
            self.jumps += 1;
            self.first.get_or_insert(self.frames);
            if past.abs() > self.worst.abs() {
                self.worst = past;
                self.worst_at = Some((before.rows.first().map_or((usize::MAX, 0), |top| top.key), row));
            }
            if self.traces.len() < 3 {
                self.traces.push(Trace {
                    frame: self.frames,
                    owed: band,
                    view: (after.snap.top, after.snap.bottom),
                    before: before.rows.iter().filter(|row| before.sighted(row)).copied().collect(),
                    after: after.rows.iter().filter(|row| after.sighted(row)).copied().collect(),
                    anchors: (before.anchor, after.anchor),
                    kept: before.kept.clone(),
                });
            }
        }
        // What was owed and has been moved is paid; a move beyond it clears the debt and does not make a credit that the next frame would be judged by.
        let left = self.owed - scroll;
        self.owed = if !self.rules.carry || left * self.owed < 0.0 { 0.0 } else { left };
    }

    /// The row of the table: the walk, its pane, its frames, its jumps, the worst of them in points, the kind of the row at the top of the list in the frame of the worst one
    /// and of the row that went, the frame of the first, the frames that could not be judged, what the hand gave, how far the list went, and the farthest any row went beyond.
    fn row(&self, opened: &Opened, cx: &mut TestAppContext) -> String {
        let (top, row) = match self.worst_at {
            Some((top, row)) => cx.update(|cx| (kind_of(&opened.view, top, cx), kind_of(&opened.view, row, cx))),
            None => ("-".to_string(), "-".to_string()),
        };
        format!(
            "walk\t{}\t{}x{}\t{}\t{}\t{:+.1}\t{top}\t{row}\t{}\t{}\t{:.0}\t{:.0}\t{:.1}\t{:.1}\t{:.1}\t{}",
            self.name,
            self.pane.0,
            self.pane.1,
            self.frames,
            self.jumps,
            self.worst,
            self.first.map_or("-".to_string(), |at| at.to_string()),
            self.blind,
            self.gave,
            self.moved,
            self.farthest,
            self.absorbed,
            self.drift,
            self.spent.as_micros() / self.frames.max(1) as u128,
        )
    }
}

impl Walk {
    /// The first jumps, row by row: what each row of the list was and where it stood before the frame and after it.
    fn explain(&self, opened: &Opened, cx: &mut TestAppContext) {
        for trace in &self.traces {
            eprintln!(
                "  {}: jump in frame {}: owed {:+.1} to {:+.1}, the box {:.0} to {:.0}",
                self.name, trace.frame, trace.owed.0, trace.owed.1, trace.view.0, trace.view.1
            );
            let ((was, was_in), (now, now_in)) = trace.anchors;
            let kept: Vec<String> = trace.kept.iter().map(|height| format!("{height:.0}")).collect();
            let kept = if kept.is_empty() { "not read (CURSIO_WALKS_KEPT=1 reads them)".to_string() } else { kept.join(", ") };
            eprintln!("    the list stood at row {was} + {was_in:.1} and stands at row {now} + {now_in:.1}; it kept these heights for the rows over the top, nearest first: {kept}");
            for (when, rows) in [("before", &trace.before), ("after ", &trace.after)] {
                let line: Vec<String> =
                    rows.iter().map(|row| format!("[{} {},{}: {:.0} to {:.0}]", cx.update(|cx| kind_of(&opened.view, row.key, cx)), row.key.0, row.key.1, row.top, row.bottom)).collect();
                eprintln!("    {when}: {}", line.join(" "));
            }
        }
    }
}

/// A walk is told: its row of the table, and how its first jumps looked.
fn report(walk: &Walk, opened: &Opened, cx: &mut TestAppContext) {
    record(&walk.row(opened, cx));
    walk.explain(opened, cx);
}

fn header() {
    eprintln!("walk\tname\tpane\tframes\tjumps\tworst (pts)\trow at the top at the worst frame\trow that went\tfirst jump\tblind\tgave\tmoved\tfarthest\tabsorbed\tdrift\tus per frame");
}

/// `frames` frames of a hand: before each, `hand` does what the hand does (its events, a resize, a press) and says what it gave, in points, and whether it drew a frame itself
/// (a Thread that is told something draws one), which is judged as a frame of its own.
fn walk(
    cx: &mut TestAppContext,
    opened: &Opened,
    name: &str,
    pane: (f32, f32),
    frames: usize,
    rules: Rules,
    mut hand: impl FnMut(usize, &Opened, &mut TestAppContext) -> (f32, bool),
) -> Walk {
    let mut walk = Walk::new(name, pane, rules);
    opened.draw(cx);
    let mut before = look(opened, cx);
    for k in 0..frames {
        let (gave, drew) = hand(k, opened, cx);
        walk.give(gave);
        if drew {
            let mid = look(opened, cx);
            walk.step(&before, &mid);
            before = mid;
        }
        let started = std::time::Instant::now();
        opened.frame(cx);
        walk.spent += started.elapsed();
        let now = look(opened, cx);
        walk.step(&before, &now);
        before = now;
    }
    walk
}

/// The list keeps the rows where it paints them, a constant away (the list's own padding over its first row, which the list's place for a row leaves out): the top of the first
/// block of each item that is one row of the list, and the end of the last block of each item, are where the paint recorded them, less that constant, for every such row in sight.
/// True when two rows or more could be compared; the walk asks again some frames on where the box shows one long block and nothing to compare it with.
fn agree(opened: &Opened, cx: &mut TestAppContext) -> bool {
    let seen = look(opened, cx);
    let (top, height) = (seen.snap.top, seen.snap.bottom - seen.snap.top);
    let mut apart: Vec<(String, f32)> = Vec::new();
    for row in seen.rows.iter().filter(|row| seen.sighted(row)) {
        let (item, part) = row.key;
        if part == 0 && seen.snap.single.contains(&item) && let Some(painted) = seen.snap.top_of(item) {
            apart.push((format!("the top of item {item}"), painted - top - row.top));
        }
        if row.last && let Some(gap) = seen.snap.ends.get(&item) {
            apart.push((format!("the end of item {item}"), gap + height - row.bottom));
        }
    }
    if apart.len() < 2 {
        return false;
    }
    let first = apart[0].1;
    assert!((0.0..=60.0).contains(&first), "the paint is the list's padding below where the list keeps the rows, not {first}: {apart:?}");
    for (what, by) in &apart {
        assert!((by - first).abs() < 0.6, "{what} is painted {by} below where the list keeps it, and the first one {first}: {apart:?}");
    }
    true
}

/// A walk that is green: no frame of it moved a row in sight by more than the hand allowed.
fn held(done: &Walk) {
    assert_eq!(
        done.jumps,
        0,
        "{}: {} of {} frames moved a row in sight by more than the hand gave, the worst by {:+.1} points (the first in frame {})",
        done.name,
        done.jumps,
        done.frames,
        done.worst,
        done.first.map_or("-".to_string(), |at| at.to_string()),
    );
}

// ---- the walks ---------------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_slow_climb_with_a_pad_and_the_way_back_down_move_no_row_by_more_than_the_hand_gave(cx: &mut TestAppContext) {
    let opened = open_the_thread(cx, BIG, Vec::new());
    header();
    let rows = cx.update(|cx| opened.view.read(cx).rows.len());
    eprintln!("the Thread has {rows} rows");
    let mut compared = 0;
    let up = walk(cx, &opened, "a_pad_up", BIG, 300, PAD_RULES, |k, opened, cx| {
        // On the way, where rows of their own are in sight, the rows that the walk reads are where the paint put them.
        if k % 10 == 0 && agree(opened, cx) {
            compared += 1;
        }
        send(opened, cx, pad(PAD));
        (PAD, false)
    });
    eprintln!("the rows that the list keeps were compared with the paint's in {compared} of 30 frames of the climb");
    assert!(compared >= 1, "the rows that the list keeps were never compared with the paint's");
    let back = walk(cx, &opened, "a_pad_down", BIG, 300, PAD_RULES, |_, opened, cx| {
        send(opened, cx, pad(-PAD));
        (-PAD, false)
    });
    for done in [&up, &back] {
        report(done, &opened, cx);
    }
    assert!(rows >= 380, "the Thread has about four hundred rows: {rows}");
    assert!(up.moved > 0.9 * up.gave, "the list followed the hand up: {} of {}", up.moved, up.gave);
    held(&up);
    held(&back);
}

#[gpui_kit::test]
fn a_slow_climb_with_a_wheel_and_the_way_back_down_move_no_row_by_more_than_the_wheel_gave(cx: &mut TestAppContext) {
    let opened = open_the_thread(cx, BIG, Vec::new());
    header();
    let line = cx.update_window(opened.handle, |_, window, _| f32::from(window.line_height())).expect("the window is open");
    let rules = Rules { carry: true, top_only: false };
    let up = walk(cx, &opened, "b_notch_up", BIG, 300, rules, |k, opened, cx| {
        if k % 6 == 0 {
            send(opened, cx, notch(1.0));
            (line, false)
        } else {
            (0.0, false)
        }
    });
    let back = walk(cx, &opened, "b_notch_down", BIG, 300, rules, |k, opened, cx| {
        if k % 6 == 0 {
            send(opened, cx, notch(-1.0));
            (-line, false)
        } else {
            (0.0, false)
        }
    });
    for done in [&up, &back] {
        report(done, &opened, cx);
    }
    assert!(up.moved > 0.8 * up.gave, "the list followed the wheel up: {} of {}", up.moved, up.gave);
    held(&up);
    held(&back);
}

#[gpui_kit::test]
fn an_answer_that_streams_below_a_reader_who_is_far_above_the_end_moves_nothing_in_sight(cx: &mut TestAppContext) {
    let opened = open_the_thread(cx, BIG, at_work());
    header();
    let gone = opened.put(cx, Start::Above(600.0));
    assert!(gone >= 600.0, "the reader is 600 points above the end: {gone}");
    let streaming = walk(cx, &opened, "c_streams_below", BIG, 90, PAD_RULES, |k, opened, cx| {
        let told = vec![said(format!(" And {k} more: {}", "word ".repeat(12)), false)];
        hear(cx, opened.handle, &opened.terminal, &opened.view, told);
        (0.0, true)
    });
    report(&streaming, &opened, cx);
    held(&streaming);
}

/// What a row above the view does to change its height.
#[derive(Clone, Copy, Debug)]
enum Change {
    /// The line of a run of work opens, and shuts again.
    Run,
    /// A thought that is a row of its own opens, and shuts again.
    Thought,
    /// The card of a command that is inside an open run opens, and shuts again.
    Command,
    /// A picture that a call printed comes: its file is written and the row is measured again.
    Picture,
}

/// The item that `change` is done to, in the middle of those that it can be done to, and the item that follows it (and the rows that belong to it: a run's line is followed by
/// the item after the run).
fn target_of(opened: &Opened, cx: &mut TestAppContext, change: Change) -> (usize, usize) {
    cx.update(|cx| {
        let view = opened.view.read(cx);
        let Some(log) = view.terminal.read(cx).chat() else { panic!("the Thread is a chat") };
        // The picture of the late call is near the end of the Thread: the rest of the changes are looked for where the reader can stand under them and still have a Thread below.
        let upto = if matches!(change, Change::Picture) { log.items.len() } else { log.items.len().saturating_sub(40) };
        // A Thread that is built from a window of its last items has no row for the items before it: they are not looked for.
        let found: Vec<usize> = (view.from..upto)
            .filter(|at| match (change, log.items.get(*at), view.slots.get(*at)) {
                (Change::Run, _, Some(slot)) => matches!(slot.shown, Shown::Run(_)),
                (Change::Thought, Some(Item::Thought(_)), Some(slot)) => slot.shown == Shown::Plain,
                (Change::Command, Some(Item::Tool(tool)), Some(slot)) => {
                    tool.kind == "execute" && matches!(slot.shown, Shown::Inside(first) if view.slots.get(first).is_some_and(|line| view.fold_open(first, line.shut)))
                }
                (Change::Picture, Some(Item::Tool(tool)), _) => tool.title.contains("screen_screenshot"),
                _ => false,
            })
            .collect();
        assert!(!found.is_empty(), "{change:?}: an item that it can be done to");
        let at = found[found.len() / 2];
        let under = match view.slots[at].shown {
            Shown::Run(count) => at + count,
            _ => at + 1,
        };
        (at, under)
    })
}

/// The reader is put with the item `item` at the top of the list, at rest.
fn stand_at(opened: &Opened, cx: &mut TestAppContext, item: usize) {
    cx.update(|cx| {
        opened.view.update(cx, |view, cx| {
            let rows = view.list_rows_of(item).expect("the item is a row of the list");
            view.list.update(cx, |list, cx| list.scroll_to_item(rows.start, cx));
        });
    });
    opened.settle(cx, 1500);
}

/// Does `change` to the item `at` (again, for the second time, which puts it back).
fn change_it(opened: &Opened, cx: &mut TestAppContext, change: Change, at: usize) {
    cx.update(|cx| {
        opened.view.update(cx, |view, cx| match change {
            Change::Run => {
                let Shown::Run(count) = view.slots[at].shown else { panic!("item {at} is the line of a run") };
                view.toggle_fold(at, count, cx);
            }
            Change::Thought => view.toggle(&format!("thought-{at}"), at, cx),
            Change::Command => view.toggle(&format!("tool-{at}"), at, cx),
            Change::Picture => {
                let path = late_picture();
                if !path.exists() {
                    std::fs::copy(picture_file("late-source.png", 480, 300), &path).expect("the picture is written");
                }
                if let Some(rows) = view.list_rows_of(at) {
                    view.list.update(cx, |list, cx| list.remeasure_items(rows, cx));
                }
                cx.notify();
            }
        });
    });
}

/// A reader who stands with the changed row just over his view (`near`: it is the item before the one at the top, and the list measures it itself) or well above it (fourteen
/// items, more than the list measures of its own), the row changed, and 40 frames after it, then the change put back and 40 frames more: nothing in sight moves, since the hand gave nothing.
fn above_the_view(cx: &mut TestAppContext, name: &str, change: Change, near: bool) -> Walk {
    let opened = open_the_thread(cx, BIG, Vec::new());
    header();
    let (at, under) = target_of(&opened, cx, change);
    let top = if near { under } else { under + 14 };
    stand_at(&opened, cx, top);
    let seen = look(&opened, cx);
    let at_top = seen.rows.first().map_or(0, |row| row.key.0);
    let kept = if seen.kept.is_empty() { String::new() } else { format!("; the list keeps these heights for the rows over it: {:?}", seen.kept) };
    eprintln!("{name}: {change:?} at item {at}, the reader's top item is {at_top}{kept}");
    assert!(at_top >= under, "{name}: the changed row is wholly over the view: {at_top} after {under}");
    let both = walk(cx, &opened, name, BIG, 80, PAD_RULES, |k, opened, cx| {
        if k % 40 == 0 && !(matches!(change, Change::Picture) && k > 0) {
            change_it(opened, cx, change, at);
        }
        (0.0, false)
    });
    report(&both, &opened, cx);
    both
}

/// The walks of `above_the_view` for `change`, each near (`true`) or far: told first, then pinned. A change that is just over the view really changed a height there, and the list took it up.
fn above_the_views(cx: &mut TestAppContext, change: Change, ways: &[(&str, bool)]) {
    let walks: Vec<(Walk, bool)> = ways.iter().map(|(name, near)| (above_the_view(cx, name, change, *near), *near)).collect();
    for (done, near) in &walks {
        if *near {
            assert!(done.drift >= 4.0, "{}: the change really changed a height over the view, and the list took it up: {}", done.name, done.drift);
        }
        held(done);
    }
}

/// A reader who stands a little under a row (the item after the changed one, and `gap` items more), the row changed, the list given its time to take the change up, and then a
/// pad that climbs through the Thread, the changed row among the rows it comes to: that row has no more right to move what is in sight than any other.
fn climb_into(cx: &mut TestAppContext, name: &str, change: Change, gap: usize) -> Walk {
    let opened = open_the_thread(cx, BIG, Vec::new());
    header();
    let (at, under) = target_of(&opened, cx, change);
    stand_at(&opened, cx, under + gap);
    change_it(&opened, cx, change, at);
    opened.settle(cx, 600);
    let climb = walk(cx, &opened, name, BIG, 400, PAD_RULES, |_, opened, cx| {
        send(opened, cx, pad(PAD));
        (PAD, false)
    });
    eprintln!("{name}: {change:?} at item {at}, the reader began {gap} items under it");
    report(&climb, &opened, cx);
    climb
}

/// The climbs of `climb_into` for `change`, a reader who begins under the changed row (`gap` 0) and one who begins some items under it: told first, then pinned.
fn climbs_into(cx: &mut TestAppContext, change: Change, ways: [(&str, usize); 2]) {
    let walks: Vec<Walk> = ways.iter().map(|(name, gap)| climb_into(cx, name, change, *gap)).collect();
    for done in &walks {
        held(done);
    }
}

#[gpui_kit::test]
fn a_run_that_opened_above_is_climbed_into_without_a_jump(cx: &mut TestAppContext) {
    climbs_into(cx, Change::Run, [("d2_run_near", 0), ("d2_run_far", 14)]);
}

#[gpui_kit::test]
fn a_thought_that_opened_above_is_climbed_into_without_a_jump(cx: &mut TestAppContext) {
    climbs_into(cx, Change::Thought, [("d2_thought_near", 0), ("d2_thought_far", 14)]);
}

#[gpui_kit::test]
fn a_command_card_that_opened_above_is_climbed_into_without_a_jump(cx: &mut TestAppContext) {
    climbs_into(cx, Change::Command, [("d2_command_near", 0), ("d2_command_far", 14)]);
}

#[gpui_kit::test]
fn a_picture_that_came_above_is_climbed_into_without_a_jump(cx: &mut TestAppContext) {
    climbs_into(cx, Change::Picture, [("d2_picture_near", 0), ("d2_picture_far", 14)]);
}

#[gpui_kit::test]
fn a_run_that_opens_just_above_the_view_moves_nothing_in_sight(cx: &mut TestAppContext) {
    above_the_views(cx, Change::Run, &[("d_run_near", true)]);
}

#[gpui_kit::test]
fn a_run_that_opens_far_above_the_view_moves_nothing_in_sight(cx: &mut TestAppContext) {
    above_the_views(cx, Change::Run, &[("d_run_far", false)]);
}

#[gpui_kit::test]
fn a_thought_that_opens_above_the_view_moves_nothing_in_sight(cx: &mut TestAppContext) {
    above_the_views(cx, Change::Thought, &[("d_thought_near", true), ("d_thought_far", false)]);
}

#[gpui_kit::test]
fn a_command_card_that_opens_above_the_view_moves_nothing_in_sight(cx: &mut TestAppContext) {
    above_the_views(cx, Change::Command, &[("d_command_near", true), ("d_command_far", false)]);
}

#[gpui_kit::test]
fn a_picture_that_comes_late_above_the_view_moves_nothing_in_sight(cx: &mut TestAppContext) {
    above_the_views(cx, Change::Picture, &[("d_picture_near", true)]);
}

#[gpui_kit::test]
fn a_change_of_the_panes_width_in_the_middle_of_a_climb_holds_the_row_at_the_top(cx: &mut TestAppContext) {
    let opened = open_the_thread(cx, BIG, Vec::new());
    header();
    let front = Front::told();
    let narrow = (620.0, BIG.1);
    let rules = Rules { carry: false, top_only: true };
    let climb = walk(cx, &opened, "e_width_changes", BIG, 300, rules, |k, opened, cx| {
        if k == 100 {
            resize(opened, cx, narrow);
        }
        if k == 200 {
            resize(opened, cx, BIG);
        }
        send(opened, cx, pad(PAD));
        (PAD, false)
    });
    drop(front);
    report(&climb, &opened, cx);
    held(&climb);
}

/// A brisk swipe of a trackpad, up from the end: `by` points in each of 50 frames, which is a few rows in each frame in this Thread. The walks above are the slow hand (8 points); this is
/// what the same list does when the hand is some eight and some twenty-four times as quick, in a Thread whose runs were opened `quiet_ms` before the reader came.
fn swipe_up(cx: &mut TestAppContext, name: &str, by: f32, quiet_ms: u64) -> Walk {
    let opened = open_the_thread_after(cx, BIG, Vec::new(), quiet_ms);
    header();
    let swipe = walk(cx, &opened, name, BIG, 50, PAD_RULES, |_, opened, cx| {
        send(opened, cx, pad(by));
        (by, false)
    });
    report(&swipe, &opened, cx);
    assert!(swipe.moved > 0.8 * swipe.gave, "{name}: the list followed the swipe: {} of {}", swipe.moved, swipe.gave);
    swipe
}

/// Runs that were opened some seconds before the reader came: every row of them is first drawn long after the change, and a disclosure that is drawn as it is now plays nothing, so the
/// swipe moves no row in sight by more than the hand gave, whatever the speed of the hand.
#[gpui_kit::test]
fn a_swipe_of_sixty_four_points_a_frame_over_runs_opened_long_ago_moves_no_row_by_more_than_the_hand_gave(cx: &mut TestAppContext) {
    held(&swipe_up(cx, "g_swipe_64_long_ago", 64.0, 2600));
}

#[gpui_kit::test]
fn a_swipe_of_a_hundred_and_ninety_two_points_a_frame_over_runs_opened_long_ago_moves_no_row_by_more_than_the_hand_gave(cx: &mut TestAppContext) {
    held(&swipe_up(cx, "g_swipe_192_long_ago", 192.0, 2600));
}

/// Runs that were opened a moment before the reader came (400 ms): the rows of such a run are laid out for the first time in the 400 points that the list builds over its box, which a
/// swipe crosses in two or three frames, and a disclosure that changed less than two seconds before it is first drawn used to play the change there, out of sight, so that each of them
/// stood a few points further on in each frame in which the hand crossed it (the thought of a run 52, 58, 66, and a line of work 18, 22, 28; the list as it was before `keep_fresh` went
/// 46 points beyond the hand in both of these walks, and after it 7.5 and 18). A row laid out out of sight is drawn as it is now and plays nothing (`motion::Disclosures::look`), so the
/// swipe moves no row in sight by more than the hand gave, as it does over runs opened long ago.
#[gpui_kit::test]
fn a_swipe_of_sixty_four_points_a_frame_over_runs_opened_a_moment_ago_moves_no_row_by_more_than_the_hand_gave(cx: &mut TestAppContext) {
    held(&swipe_up(cx, "g_swipe_64_a_moment_ago", 64.0, 400));
}

#[gpui_kit::test]
fn a_swipe_of_a_hundred_and_ninety_two_points_a_frame_over_runs_opened_a_moment_ago_moves_no_row_by_more_than_the_hand_gave(cx: &mut TestAppContext) {
    held(&swipe_up(cx, "g_swipe_192_a_moment_ago", 192.0, 400));
}

/// The control of the walks above: the climb into the card of a command that opened over the view, in a list that leaves the rows over the top as it measured them and plays the moves of a
/// row that it lays out out of sight. If this does not jump, the green of the walks is for want of looking and not for what the list does. MENDED in b2475 to the new fact, over the line and not
/// in the pin: this climb jumped by 46 points with only the first of those two, because the card's change was played, out of sight, by the row that the list laid out for its overdraw and the height
/// that it kept of the row was the one of the first frame of that move (`motion::out_of_sight`); that is mended, and a list that only leaves the rows as it measured them no longer jumps here
/// (0 frames of 400; the same climb into a picture does not jump in such a list either), so the control gives the list the old play back too, which is the list as it stood before
/// `keep_fresh` and before the rows of the overdraw stopped playing. What it asks is what it always asked: that the walk sees a jump where there is one (one frame, by about the height that the card gained).
#[gpui_kit::test]
fn a_list_that_leaves_the_rows_over_the_top_as_it_measured_them_is_seen_to_jump_by_the_walks(cx: &mut TestAppContext) {
    super::super::scroller::leave_stale(true);
    super::super::motion::play_when_out_of_sight(true);
    let climb = climb_into(cx, "x_command_near_stale", Change::Command, 0);
    super::super::motion::play_when_out_of_sight(false);
    super::super::scroller::leave_stale(false);
    assert!(climb.jumps > 0, "without the rows kept fresh the climb into the card jumps, and the walk sees it: {} frames of {}", climb.jumps, climb.frames);
    assert!(climb.worst.abs() > 20.0, "and by about the height that the card gained: {:+.1}", climb.worst);
}

// ---- the record of a page that jumped ------------------------------------------------------------------------------------------------------------

/// The reader, a few screens above the end of the Thread, by the hand: the list does not follow its end any more.
fn climb_a_little(opened: &Opened, cx: &mut TestAppContext) {
    for _ in 0..40 {
        send(opened, cx, pad(PAD));
        opened.frame(cx);
    }
}

#[gpui_kit::test]
fn a_jump_that_no_hand_made_is_one_line_in_the_record_and_in_the_file_of_the_window(cx: &mut TestAppContext) {
    let _front = Front::told();
    let opened = open_the_thread(cx, BIG, Vec::new());
    climb_a_little(&opened, cx);
    assert!(scroll_jumps::told_here().is_empty(), "a hand that climbs and a window that settles tell nothing: {:?}", scroll_jumps::told_here());
    // The list is taken 40 points on behind the back of the hand's count, as a jump would take it.
    cx.update(|cx| opened.view.read(cx).list.clone().update(cx, |list, _| list.stand_in_jump(40.0, "stand-in")));
    opened.frame(cx);
    let lines = scroll_jumps::told_here();
    assert_eq!(lines.len(), 1, "one line for the one frame: {lines:?}");
    let line = &lines[0];
    for part in [r#""list":"chat-list""#, r#""hand":0.0"#, r#""moved":-40.0"#, r#""beyond":-40.0"#, r#""why":"stand-in""#] {
        assert!(line.contains(part), "{part} is in the line: {line}");
    }
    assert!(line.starts_with(r#"{"t":"#) && line.ends_with('}') && !line.contains('\n'), "one object on one line: {line}");
    // The frames after it, with the hand still, tell nothing more.
    for _ in 0..3 {
        opened.frame(cx);
    }
    assert_eq!(scroll_jumps::told_here().len(), 1, "a page that stands still is not a jump");
    // The file in the window's home holds the line (it is written at once, or with the look after the gap of a tenth of a second that two writes keep).
    let file = crate::config::data_dir().join("scroll-jumps.jsonl");
    for _ in 0..40 * crate::testkit::slack() {
        if std::fs::read_to_string(&file).is_ok_and(|text| text.contains(r#""why":"stand-in""#)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
        opened.frame(cx);
    }
    let text = std::fs::read_to_string(&file).expect("the file is there");
    assert!(text.lines().count() <= 200 && text.lines().all(|line| line.starts_with('{') && line.ends_with('}')), "the file holds lines of the record and no more than 200");
    assert!(text.contains(r#""why":"stand-in""#), "the line is in the file");
}

/// The best of three runs of `work` on the list, on the thread's own CPU clock (a machine that is busy does not say what the code does not), and the rows that it read.
fn best_of_three(cx: &mut TestAppContext, list: &Entity<super::super::scroller::MessageScrollerState>, work: impl Fn(&mut super::super::scroller::MessageScrollerState) -> usize) -> (std::time::Duration, usize) {
    (0..3)
        .map(|_| {
            let began = crate::testkit::mutate::thread_cpu_time();
            let rows = cx.update(|cx| list.update(cx, |list, _| work(list)));
            (crate::testkit::mutate::thread_cpu_time().saturating_sub(began), rows)
        })
        .min()
        .expect("three runs")
}

/// What a look may cost beside the reads that it makes (the rows in sight and the list's place, which the list is asked for in every frame anyway), as a multiple: the look sets
/// two short lists side by side and keeps one of them, and it is held to this so that a file, a lock or a copy that a later edit puts into every frame is seen.
const LOOK_AT_MOST_TIMES_THE_READS: f64 = 6.0;

#[gpui_kit::test]
fn the_look_of_a_frame_in_which_nothing_is_wrong_costs_next_to_nothing(cx: &mut TestAppContext) {
    let _front = Front::told();
    let opened = open_the_thread(cx, BIG, Vec::new());
    const LOOKS: usize = 20_000;
    let list = cx.update(|cx| opened.view.read(cx).list.clone());
    // Where the reader stands, row after row of the Thread: the cost of a look is that of the rows that it reads, from one (a tall block that fills the box) to eight. Each place is
    // measured twice on the same thread, one right after the other: the reads alone, and the look with the same reads in it.
    let (mut worst, mut most_rows, mut least_rows) = ((0.0_f64, std::time::Duration::ZERO, std::time::Duration::ZERO), 0, usize::MAX);
    for _ in 0..14 {
        for _ in 0..25 {
            send(&opened, cx, pad(PAD * 5.0));
            opened.frame(cx);
        }
        let (reading, read) = best_of_three(cx, &list, |list| list.read_times(LOOKS));
        let (looking, rows) = best_of_three(cx, &list, |list| list.look_times(LOOKS));
        assert_eq!(rows, read, "the look reads the rows that the reads read");
        let ratio = looking.as_secs_f64() / reading.as_secs_f64().max(1e-9);
        if ratio > worst.0 {
            worst = (ratio, looking, reading);
        }
        (most_rows, least_rows) = (most_rows.max(rows), least_rows.min(rows));
    }
    let (ratio, looking, reading) = worst;
    record(&format!(
        "record\tlook_of_a_frame\tcpu_ns_per_look\t{}\tcpu_ns_per_read\t{}\tratio\t{ratio:.2}\trows_read\t{least_rows}..{most_rows}\t(the tests are built at opt-level 0)",
        looking.as_nanos() / LOOKS as u128,
        reading.as_nanos() / LOOKS as u128
    ));
    assert!(most_rows > 1, "the rows in sight were read: {most_rows}");
    assert!(ratio < LOOK_AT_MOST_TIMES_THE_READS, "a look of the rows in sight in a Thread of four hundred rows costs {ratio:.2} times the reads that it makes ({looking:?} and {reading:?} for {LOOKS})");
}

// ---- the arithmetic of a walk ---------------------------------------------------------------------------------------------------------------

fn looked(rows: &[((usize, usize), f32, f32)]) -> Look {
    Look {
        snap: Snap { top: 0.0, bottom: 500.0, ..Snap::default() },
        rows: rows.iter().map(|(key, top, bottom)| Placed { key: *key, top: *top, bottom: *bottom, last: true }).collect(),
        offset: 0.0, extent: 0.0, anchor: (0, 0.0), kept: Vec::new(),
    }
}

#[test]
fn how_far_a_move_is_beyond_the_band_that_the_hand_allowed() {
    assert_eq!(beyond(8.0, (0.0, 8.0)), 0.0, "all of what the hand gave");
    assert_eq!(beyond(3.0, (0.0, 8.0)), 0.0, "a part of it is a glide that is not done");
    assert_eq!(beyond(0.0, (0.0, 8.0)), 0.0, "a stop is no jump");
    assert_eq!(beyond(41.0, (0.0, 8.0)), 33.0, "the move of the owner's recording over a pad of 8");
    assert_eq!(beyond(-5.0, (0.0, 8.0)), -5.0, "the other way");
    assert_eq!(beyond(-8.0, (-8.0, 0.0)), 0.0, "a hand that takes the reader down");
    assert_eq!(beyond(2.0, (0.0, 0.0)), 2.0, "a hand that gave nothing allows nothing");
}

#[test]
fn a_frame_is_judged_by_the_rows_in_sight_and_the_row_at_the_top_is_named() {
    let before = looked(&[((1, 0), -20.0, 60.0), ((2, 0), 60.0, 200.0), ((2, 1), 200.0, 300.0), ((3, 0), 300.0, 480.0), ((4, 0), 600.0, 900.0)]);
    let steady = looked(&[((1, 0), -12.0, 68.0), ((2, 0), 68.0, 208.0), ((2, 1), 208.0, 308.0), ((3, 0), 308.0, 488.0), ((4, 0), 608.0, 908.0)]);
    let verdict = judge(&before, &steady, (0.0, 8.0));
    assert_eq!(verdict.scroll, Some(8.0));
    assert_eq!(verdict.worst.0, 0.0, "every row went by what the hand gave");
    // The rows from the block (2, 1) down went 40 more than the others: a jump in the middle of the view, which the row at the top does not see.
    let jumped = looked(&[((1, 0), -12.0, 68.0), ((2, 0), 68.0, 208.0), ((2, 1), 248.0, 348.0), ((3, 0), 348.0, 528.0), ((4, 0), 648.0, 948.0)]);
    let verdict = judge(&before, &jumped, (0.0, 8.0));
    assert_eq!(verdict.scroll, Some(8.0), "most of the rows went by 8");
    assert_eq!(verdict.worst.0, 40.0, "a block that went 48 when the hand gave 8");
    assert_eq!(verdict.top.0, 0.0, "the row at the top went by what the hand gave");
    assert_eq!(verdict.top.1, (1, 0));
    // A row that is far below the box and goes by itself is nothing the reader sees.
    let far = looked(&[((1, 0), -12.0, 68.0), ((2, 0), 68.0, 208.0), ((2, 1), 208.0, 308.0), ((3, 0), 308.0, 488.0), ((4, 0), 900.0, 1200.0)]);
    assert_eq!(judge(&before, &far, (0.0, 8.0)).worst.0, 0.0, "the row that was below the box and is below it is not in sight");
    assert_eq!(judge(&before, &looked(&[((9, 0), 0.0, 10.0)]), (0.0, 8.0)).scroll, None, "no row in sight in both frames, nothing to say");
}
