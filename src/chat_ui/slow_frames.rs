//! The record of the frames that were slow while a Thread scrolled. The window keeps one small file, `slow-frames.jsonl` in its home, and puts a line into it for each frame
//! that was drawn while a hand moved a list (the wheel, a pad, the scrollbar, a step of a glide) and took longer than `SLOW`. A Thread that drags under a reader's fingers is told
//! by people, and a time that is read out of a recording afterwards says nothing of the rows that were drawn in the frame or of the machine: this line says how long the frame
//! took on the clock and in the CPU time of the window's own thread (the two apart tell the code from a busy machine), how many rows the list asked the Thread for and of which kind,
//! the load of the machine and whether the window was covered.
//!
//! It is always on and costs little while nothing is wrong. A frame begins with a read of one clock, the wall clock (`began`, called where a Thread begins to draw: once for each frame
//! that draws a Thread, and none for a window that is still). It leaves out what the window builds before the Thread (the bars and the rail). A list that a hand moved (`moved`, said by what moves the list) reads the CPU clock, which is a call of the system, puts it back
//! to where the frame began by the wall time that has gone (the window's thread draws without waiting) and notes the number of each row that it is asked for (`built`); it asks for
//! one call when the frame is over (`watch`), which reads the clocks again and goes no further for a frame that took no longer than `SLOW`. Only a slow frame asks what its rows
//! are (the owner of the list knows: `Kind`), reads the load and writes: in all the others no file is opened, nothing is made and no frame is asked for.
//!
//! A line is one JSON object and NEVER holds a word of the Thread, only numbers, the name of the list and the words of `KINDS`:
//!
//! ```text
//! {"t":1763422045123,"list":"chat-list","wall_ms":41.7,"cpu_ms":38.9,"built":27,"sight":9,"rows":{"answer":12,"table":2,"code":1},"load":3.4,"covered":false}
//! ```
//!
//! `t` is the time (milliseconds since the epoch), `wall_ms` how long the frame took from the start of the Thread's draw to the end of the frame's presenting, `cpu_ms` how much of that the window's thread was
//! at work, `built` how many rows the list asked the Thread for in the frame (the rows over and under the view that it lays out for its overdraw
//! are counted), `sight` how many of them were in view, `rows` how many of the built rows were of each kind of `KINDS` (a kind with none is left out), `load` the one-minute load of the
//! machine (left out where the system does not say) and `covered` whether the window was covered or hidden: a frame is not shown then and the system slows what the window does.
//!
//! The file never holds more than 200 lines: past them the older half goes. It is the record of a page that jumped (`scroll_jumps::Record`) with another file, written whole or not at all.

use super::code_blocks::SharedBlock;
use super::scroll_jumps::Record;
use super::table_rows;
use crate::acp::Detail;
use gpui_kit::{App, ElementId};
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// How long a frame may take, while a hand moves the list, before it is told: two frames at sixty a second.
pub(super) const SLOW: Duration = Duration::from_millis(32);

/// The kinds of row that a line counts, one word each, from a table and never from the Thread: the seven of the record of a page that jumped (`scroll_jumps::KINDS`) less its `other`,
/// the three that differ in what they cost to draw (a table, a block of code, a change of a file), and `other`, which is every row that is none of them (a note, a plan, a question, the
/// way to the earlier rows).
pub(super) const KINDS: [&str; 11] = ["answer", "thought", "run", "tool", "user", "picture", "table", "code", "diff", "footer", "other"];

/// The file, in the window's home.
const FILE: &str = "slow-frames.jsonl";

/// What tells the kind of the row at a number, as one word of `KINDS`: the owner of the list knows its rows (`MessageScroller::with_slow_kind`).
pub(super) type Kind = Rc<dyn Fn(usize, &App) -> &'static str>;

/// The two clocks at one moment: the wall clock, and the CPU time that the window's thread has used, in milliseconds.
#[derive(Clone, Copy)]
pub(super) struct Clocks {
    pub wall: Instant,
    pub cpu: f64,
}

impl Clocks {
    pub(super) fn now() -> Self {
        Self { wall: Instant::now(), cpu: crate::os_time::thread_cpu_ms() }
    }
}

/// What a frame that was slow was, before it is a line.
pub(super) struct Slow {
    pub wall_ms: f64,
    pub cpu_ms: f64,
    /// The rows that the list asked the Thread for, in the order that it asked.
    pub built: Vec<u32>,
    /// The rows in view in the frame.
    pub sight: Range<usize>,
    pub covered: bool,
    pub list: String,
}

/// What a window keeps of the frame that is being drawn.
#[derive(Default)]
pub(super) struct Watch {
    /// The clocks when the frame began; none until a frame has begun, and none again once its end has been looked at.
    began: Option<Clocks>,
    /// A list that a hand moved is drawn in this frame and its rows are noted.
    armed: bool,
    covered: bool,
    sight: Range<usize>,
    list: Option<ElementId>,
    built: Vec<u32>,
}

impl Watch {
    /// A frame begins at `at`: what the last one noted is let go.
    pub(super) fn begin(&mut self, at: Clocks) {
        self.began = Some(at);
        self.armed = false;
        self.built.clear();
    }

    /// A list that a hand moved is drawn in this frame: from here its rows are noted and the frame's end is looked at. False where no frame has begun (a list that is drawn on
    /// its own, as a test does) and where another list armed the frame already.
    pub(super) fn arm(&mut self, list: &ElementId, sight: &Range<usize>, covered: bool) -> bool {
        if self.began.is_none() || self.armed {
            return false;
        }
        (self.armed, self.covered, self.sight, self.list) = (true, covered, sight.clone(), Some(list.clone()));
        true
    }

    /// The CPU time of the frame's beginning, which `began` does not read (a frame that nothing scrolls pays for one clock only): read now, at `now`, it is put back by the wall time that
    /// has gone since the frame began, as the window's thread draws without waiting, so that what it used since is what the wall clock says. A frame whose beginning has its CPU time already is left.
    pub(super) fn cpu_at_begin(&mut self, now: Clocks) {
        if let Some(began) = self.began.as_mut().filter(|began| began.cpu.is_nan()) {
            began.cpu = now.cpu - now.wall.saturating_duration_since(began.wall).as_secs_f64() * 1000.0;
        }
    }

    /// The list asks the Thread for the row at `row`.
    pub(super) fn note(&mut self, row: usize) {
        if self.armed {
            self.built.push(row as u32);
        }
    }

    /// The frame is over, at `now`: what it was if it was armed and took longer than `SLOW`, and none otherwise (the frame that nothing scrolled, and the fast one). Either way the
    /// frame is done with.
    pub(super) fn end(&mut self, now: Clocks) -> Option<Slow> {
        let began = self.began.take()?;
        if !std::mem::take(&mut self.armed) {
            return None;
        }
        let wall = now.wall.saturating_duration_since(began.wall);
        if wall <= least() {
            return None;
        }
        Some(Slow {
            wall_ms: wall.as_secs_f64() * 1000.0,
            cpu_ms: (now.cpu - began.cpu).max(0.0),
            built: std::mem::take(&mut self.built),
            sight: self.sight.clone(),
            covered: self.covered,
            list: self.list.take().map(|list| list.to_string()).unwrap_or_default(),
        })
    }
}

thread_local! {
    /// A hand moved a list since a list was last drawn.
    static MOVED: Cell<bool> = const { Cell::new(false) };
    /// The frame that is being drawn has a list that a hand moved: the list notes each row that it is asked for in this one cell, and nothing else is read of it.
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static WATCH: RefCell<Watch> = RefCell::new(Watch::default());
}

// A test cannot make a frame slow; it asks for the least that a frame takes to be told to be nought, and hears the lines that this thread told (the record of the window is one for the
// whole process, and the tests that run beside this one tell lines too).
#[cfg(test)]
thread_local! {
    static LEAST: Cell<Option<Duration>> = const { Cell::new(None) };
    static HERE: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// How long a frame takes at the least to be told, as a frame that is longer than it: `SLOW`.
fn least() -> Duration {
    #[cfg(test)]
    {
        if let Some(least) = LEAST.get() {
            return least;
        }
    }
    SLOW
}

/// Every frame that a hand moved is told in this thread (`on`), or only the slow ones.
#[cfg(test)]
pub(super) fn tell_every_frame(on: bool) {
    LEAST.set(on.then_some(Duration::ZERO));
}

/// The lines that this thread told to the record, for a test.
#[cfg(test)]
pub(super) fn told_here() -> Vec<String> {
    HERE.with_borrow(|here| here.clone())
}

/// What moves a list (the pad and the wheel, the scrollbar, a step of a glide) says that a hand gave it points.
pub(super) fn moved() {
    MOVED.set(true);
}

/// A frame begins: the wall clock is read, and that is the one clock that a frame that nothing scrolls pays for (the CPU clock of its beginning is read by the list that a hand moved,
/// `Watch::cpu_at_begin`). Called where a Thread begins to draw (`ChatView::draw`), which a frame that moves its list always does and a frame that does not has no need of: the clock is
/// the Thread's own, so that a list that is drawn without the window's root being drawn (a view that only a scroll made dirty) does not read the beginning of an older frame.
pub(super) fn began() {
    ARMED.set(false);
    let at = Clocks { wall: Instant::now(), cpu: f64::NAN };
    WATCH.with_borrow_mut(|watch| watch.begin(at));
}

/// The list is asked for the row at `row`.
pub(super) fn built(row: usize) {
    if ARMED.get() {
        WATCH.with_borrow_mut(|watch| watch.note(row));
    }
}

/// A list is drawn: if a hand moved it, the rows that it is asked for in this frame are noted, and when the frame is over (after it is presented) a slow one is told. `kind` tells what the
/// rows are, and is asked of a slow frame only. A list that no hand moved costs the read of one cell.
pub(super) fn watch(list: &ElementId, sight: &Range<usize>, visible: bool, kind: Option<Kind>, cx: &mut App) {
    if !MOVED.replace(false) {
        return;
    }
    if !WATCH.with_borrow_mut(|watch| watch.arm(list, sight, !visible)) {
        return;
    }
    WATCH.with_borrow_mut(|watch| watch.cpu_at_begin(Clocks::now()));
    ARMED.set(true);
    cx.defer(move |cx| {
        ARMED.set(false);
        let Some(slow) = WATCH.with_borrow_mut(|watch| watch.end(Clocks::now())) else { return };
        let told = line_of(&slow, &|row| kind.as_ref().map_or("other", |kind| kind(row, cx)), crate::switch_timeline::unix_ms(), crate::frame_log::machine_load());
        tell(told);
    });
}

/// The line of a slow frame, with no line end. `kind` tells what the row at a number is, `at_ms` is the time and `load` the machine's.
pub(super) fn line_of(slow: &Slow, kind: &dyn Fn(usize) -> &'static str, at_ms: u64, load: Option<f64>) -> String {
    let mut rows = [0_u32; KINDS.len()];
    for row in &slow.built {
        let word = kind(*row as usize);
        rows[KINDS.iter().position(|known| *known == word).unwrap_or(KINDS.len() - 1)] += 1;
    }
    let list: String = slow.list.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.')).collect();
    let in_sight = slow.built.iter().filter(|row| slow.sight.contains(&(**row as usize))).count();
    let mut line = String::from("{");
    field(&mut line, "t", at_ms);
    field(&mut line, "list", format_args!("\"{list}\""));
    field(&mut line, "wall_ms", format_args!("{:.1}", slow.wall_ms));
    field(&mut line, "cpu_ms", format_args!("{:.1}", slow.cpu_ms));
    field(&mut line, "built", slow.built.len());
    field(&mut line, "sight", in_sight);
    let counted: Vec<String> = KINDS.iter().zip(rows).filter(|(_, count)| *count > 0).map(|(kind, count)| format!("\"{kind}\":{count}")).collect();
    field(&mut line, "rows", format_args!("{{{}}}", counted.join(",")));
    if let Some(load) = load.filter(|load| load.is_finite()) {
        field(&mut line, "load", format_args!("{load:.2}"));
    }
    field(&mut line, "covered", slow.covered);
    // The comma of the last field is the end of the line's body.
    line.pop();
    line.push('}');
    line
}

/// One `"key":value,` at the end of a line that is being made (the line is made of these, so that no text of it is a sentence of the window).
fn field(line: &mut String, key: &str, value: impl std::fmt::Display) {
    use std::fmt::Write as _;
    let _ = write!(line, "\"{key}\":{value},");
}

/// The window's own record, behind a lock (a window is one thread, a test process has many): it is made, and the file read, at the first line that is told.
fn record() -> MutexGuard<'static, Record> {
    static RECORD: OnceLock<Mutex<Record>> = OnceLock::new();
    RECORD.get_or_init(|| Mutex::new(Record::new(crate::config::data_dir().join(FILE)))).lock().unwrap_or_else(PoisonError::into_inner)
}

/// A line is told to the window's record, and the file is written at once: a frame that was slow can pay for a write of a few thousand bytes.
fn tell(line: String) {
    #[cfg(test)]
    HERE.with_borrow_mut(|here| here.push(line.clone()));
    let mut record = record();
    record.add_line(line);
    record.flush(Instant::now(), true);
}

/// What kind of row a block of an answer is, for a row that holds only it (`part`), or for the row that holds every block of a short answer (`None`): a table over a block of code over
/// the rest, which are what the row costs to draw in that order. A table is a paragraph of the library's text with a table in it (`table_rows::has_table`).
pub(super) fn answer_kind(blocks: &[SharedBlock], part: Option<usize>) -> &'static str {
    let mut kind = "answer";
    for (at, block) in blocks.iter().enumerate() {
        if part.is_some_and(|part| part != at) {
            continue;
        }
        match block {
            SharedBlock::Prose(words) if table_rows::has_table(words) => return "table",
            SharedBlock::Code { .. } => kind = "code",
            SharedBlock::Fold { body, .. } => match answer_kind(body, None) {
                "table" => return "table",
                "code" => kind = "code",
                _ => {}
            },
            _ => {}
        }
    }
    kind
}

/// Whether the details of a call show a change of a file (a line that was put in or taken out), which is what draws as a diff.
pub(super) fn is_diff(details: &[Detail]) -> bool {
    details.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)))
}
