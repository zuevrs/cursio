//! Going back through the tape of an agent's pane, as the window keeps it (the bar under the pane): where the pane stands (now, or this far back), how far the tape reaches, when
//! its program began to print again, the picture of the time that was asked for, and what is asked of the server next. It holds no GPUI and no clock of its own, so that what it
//! does can be told with times that a test gives it; `replay_ui.rs` draws it and `workspace/replay_bar.rs` is where the window hears it.
//!
//! One question is out at a time. A drag moves the pointer many times in a second and a picture takes the server a few milliseconds to build, so what is asked for is the place the
//! pointer stands at when the last answer comes, and the places between are never asked. A question that nothing answered in `LOST_AFTER` (the connection broke and was mended) is
//! forgotten, or the bar would wait for it for ever.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::{Dimensions, Row as GridRow};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell as GridCell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor, Rgb, StdSyncHandler};

use crate::server::sizes::{MOST_COLS, MOST_ROWS};
use crate::theme::TermPalette;
use crate::wire::{Moment, Request};

/// How long a question may stay unanswered before the bar asks again.
const LOST_AFTER: Duration = Duration::from_secs(5);

/// The handle this close to Now (the part of the track from there to its right end) is Now: a pane is brought back with the handle pushed to the end, not by hitting its last pixel.
const NOW_EDGE: f32 = 0.99;

/// Where the track was drawn last, as the bar saw it: its left edge and its length, in the points of the window. What a press is measured against.
pub type Track = Rc<Cell<Option<(f32, f32)>>>;

/// What the server answered (`Reply::Tape`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub reach_ms: Option<u64>,
    pub bursts: Vec<u64>,
    pub moment: Option<Moment>,
    pub said: Option<String>,
}

/// What the window has asked and has no answer to yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Reach,
    /// The picture of a time, how long before now it was asked for: the handle may have gone on by the time the answer comes, and the picture is of this.
    Moment(u64),
}

/// What the pane's place shows while it stands back: the screen of that time (and how long before now it is of, which the bar says while the handle is elsewhere), or the
/// word that nothing was kept for it.
#[derive(Clone, Debug, PartialEq)]
pub enum Past {
    Picture(Rc<Screen>, u64),
    Nothing,
}

/// Where the pane stands back: the place on the track (0 the oldest the tape holds, 1 Now) and how long before the time of the drag that was.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Back {
    fraction: f32,
    ago_ms: u64,
}

pub struct Replay {
    pane: u32,
    /// How far back the tape reached when the server last said, and when it said it.
    reach: Option<(u64, Instant)>,
    /// Whether the server has answered a question yet: before that the bar knows nothing of the tape, and after it a `None` reach is a tape that is not there.
    heard: bool,
    /// Where on the track the starts of output stood when the server told them (0 the oldest the tape held, 1 Now).
    ticks: Vec<f32>,
    back: Option<Back>,
    past: Option<Past>,
    out: Option<(Asked, Instant)>,
    /// The place of the pointer that has not been asked for yet, for the question that is out.
    wanted: Option<f32>,
    reach_wanted: bool,
    pub track: Track,
}

impl Replay {
    pub fn new(pane: u32) -> Replay {
        Replay { pane, reach: None, heard: false, ticks: Vec::new(), back: None, past: None, out: None, wanted: None, reach_wanted: false, track: Rc::new(Cell::new(None)) }
    }

    /// Whether the pane stands back: its screen is the screen of a time that has gone, and typing is off.
    pub fn back(&self) -> bool {
        self.back.is_some()
    }

    /// Whether the server said that the tape holds nothing (a pane with no agent in it, or the setting that keeps tapes is off). None before it has answered.
    pub fn has_no_tape(&self) -> Option<bool> {
        self.heard.then(|| self.reach.is_none())
    }

    /// The screen that stands over the pane's own while it stands back, once it is known.
    pub fn past(&self) -> Option<&Past> {
        self.past.as_ref().filter(|_| self.back.is_some())
    }

    fn busy(&mut self, now: Instant) -> bool {
        if self.out.is_some_and(|(_, since)| now.saturating_duration_since(since) >= LOST_AFTER) {
            self.out = None;
        }
        self.out.is_some()
    }

    /// How far back the tape goes at `now`: what the server said, and the time since, for the tape grows at its newest end.
    fn reach_at(&self, now: Instant) -> Option<u64> {
        let (ms, since) = self.reach?;
        let grown = u64::try_from(now.saturating_duration_since(since).as_millis()).unwrap_or(u64::MAX);
        Some(ms.saturating_add(grown).min(crate::pane_tape::Limits::DEFAULT.keep_ms))
    }

    /// The question that sends what is wanted, if nothing is out: the screen of the place that was last dragged to, else how far the tape reaches.
    fn ask(&mut self, now: Instant) -> Option<Request> {
        let busy = self.busy(now);
        // A place that has no length of the tape to be measured against waits for the answer to the question of how far the tape goes, which is asked unless it is out already.
        if self.wanted.is_some() && self.reach.is_none() && !self.heard && !matches!(self.out, Some((Asked::Reach, _))) {
            self.reach_wanted = true;
        }
        if busy {
            return None;
        }
        if self.reach.is_some()
            && let Some(fraction) = self.wanted.take()
            && let Some(reach) = self.reach_at(now)
        {
            let ago_ms = ((1.0 - fraction).clamp(0.0, 1.0) as f64 * reach as f64).round() as u64;
            self.back = Some(Back { fraction, ago_ms });
            self.out = Some((Asked::Moment(ago_ms), now));
            return Some(Request::TapeAt { pane: self.pane, ago_ms: Some(ago_ms) });
        }
        if std::mem::take(&mut self.reach_wanted) {
            self.out = Some((Asked::Reach, now));
            return Some(Request::TapeAt { pane: self.pane, ago_ms: None });
        }
        None
    }

    /// The bar wants to know how far the tape reaches and where its program began again (as it opens, and at each press on the track).
    pub fn ask_reach(&mut self, now: Instant) -> Option<Request> {
        self.reach_wanted = true;
        self.ask(now)
    }

    /// The bar wants to know again how far the tape reaches and where its program began again, once the question that is out has its answer and the place that was dragged to has been asked for.
    pub fn refresh_reach(&mut self) {
        self.reach_wanted = true;
    }

    /// The pointer is at this place on the track (0 the left end, 1 the right): the pane goes back to it, or to Now at the right end. The question that this makes may have to wait for the one that is out.
    pub fn drag_to(&mut self, fraction: f32, now: Instant) -> Option<Request> {
        let fraction = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 1.0 };
        if fraction >= NOW_EDGE {
            self.go_now();
            return None;
        }
        // Before the server has said how far the tape goes there is nothing to measure the place against: the place waits for the answer.
        if self.heard && self.reach.is_none() {
            return None;
        }
        self.wanted = Some(fraction);
        // The handle follows the pointer at once, and the screen follows when it comes.
        if let Some(reach) = self.reach_at(now) {
            let ago_ms = ((1.0 - fraction) as f64 * reach as f64).round() as u64;
            self.back = Some(Back { fraction, ago_ms });
        }
        self.ask(now)
    }

    /// The pane is at Now again: the screen over it goes, and an answer that is still on its way is not wanted.
    pub fn go_now(&mut self) {
        self.back = None;
        self.past = None;
        self.wanted = None;
    }

    /// The server answered. What is next to ask, if the pointer moved on while it was out.
    pub fn told(&mut self, told: Told, palette: &TermPalette, now: Instant) -> Option<Request> {
        let asked = self.out.take().map(|(asked, _)| asked);
        self.heard = true;
        self.reach = told.reach_ms.map(|ms| (ms, now));
        if asked == Some(Asked::Reach) {
            self.ticks = match told.reach_ms.filter(|&ms| ms > 0) {
                Some(reach) => told.bursts.iter().filter(|&&ago| ago <= reach).map(|&ago| 1.0 - ago as f32 / reach as f32).collect(),
                None => Vec::new(),
            };
        }
        if self.back.is_some() {
            match (&told.moment, &told.said) {
                // The picture is of the time that was asked for, which is not where the handle stands if it went on while the question was out; the late picture is still
                // the best there is to show (a bar that dropped it would show nothing new for as long as a drag goes on), and it is said to be of its own time.
                (Some(moment), _) => {
                    let ago_ms = match asked {
                        Some(Asked::Moment(ago_ms)) => ago_ms,
                        _ => moment.ago_ms,
                    };
                    self.past = Some(Past::Picture(Rc::new(Screen::of(moment, palette)), ago_ms));
                }
                (None, Some(_)) if matches!(asked, Some(Asked::Moment(_))) => self.past = Some(Past::Nothing),
                _ => {}
            }
        }
        // A tape that is gone leaves nothing to stand back on.
        if self.reach.is_none() {
            self.go_now();
        }
        self.ask(now)
    }

    /// Where the handle stands on the track (0 left, 1 the right end).
    pub fn handle(&self) -> f32 {
        self.back.map_or(1.0, |back| back.fraction)
    }

    /// Where the starts of output stand on the track.
    pub fn ticks(&self) -> &[f32] {
        &self.ticks
    }

    /// How long before now the time is that the bar says: the time of the picture that stands over the pane, and, where none does yet, the place the handle is at. A handle that is
    /// dragged on is ahead of the picture by the answer that is out, and the words that sit beside the picture are the picture's.
    fn said_ago_ms(&self, back: Back) -> u64 {
        match self.past {
            Some(Past::Picture(_, ago_ms)) => ago_ms,
            _ => back.ago_ms,
        }
    }

    /// How far back the pane stands, in the words of the bar: `Now`, or a minus and the minutes and seconds (those of the picture that is shown, `said_ago_ms`).
    pub fn label(&self) -> String {
        match self.back {
            None => tr!("Now").to_string(),
            Some(back) => format!("\u{2212}{}", clock(self.said_ago_ms(back))),
        }
    }

    /// What the head's quiet line says while the pane stands back.
    pub fn head_words(&self) -> Option<String> {
        let back = self.back?;
        Some(tr_f!("replaying {when} ago \u{b7} typing is off", when = how_long(self.said_ago_ms(back))))
    }
}

/// A time in the bar: `M:SS`, and `H:MM:SS` from the hour on.
pub fn clock(ms: u64) -> String {
    let seconds = ms.saturating_add(500) / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// How long ago a time was, in the words of the head: seconds up to a minute, then minutes, then hours.
pub fn how_long(ms: u64) -> String {
    let seconds = ms.saturating_add(500) / 1000;
    if seconds < 60 {
        return tr_f!("{n} s", n = seconds);
    }
    let minutes = (seconds + 30) / 60;
    if minutes < 60 {
        return tr_f!("{n} min", n = minutes);
    }
    let (hours, rest) = (minutes / 60, minutes % 60);
    if rest == 0 { tr_f!("{n} h", n = hours) } else { tr_f!("{h} h {m} min", h = hours, m = rest) }
}

/// The screen of a time as the window draws it: each row as the text of its cells (one letter for a cell, so that a row stands on the grid whatever the font), the colours and
/// styles of its stretches, the fills behind them, and the letters that are drawn as shapes (`blocks`).
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub cols: usize,
    pub rows: Vec<Row>,
    /// The ink of a cell's text that has no colour of its own.
    pub ink: Rgb,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub text: String,
    /// The stretches of `text`: how many bytes each is and how they look.
    pub runs: Vec<(usize, Look)>,
    pub fills: Vec<Fill>,
    pub shapes: Vec<Shape>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub ink: Rgb,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

/// A stretch of cells with a colour behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    pub col: usize,
    pub cells: usize,
    pub colour: Rgb,
}

/// A box-drawing or block letter, drawn by `blocks::paint` so that it joins the cells beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub col: usize,
    pub letter: char,
    pub ink: Rgb,
}

struct Size(usize, usize);

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.1
    }

    fn screen_lines(&self) -> usize {
        self.1
    }

    fn columns(&self) -> usize {
        self.0
    }
}

/// The colour a third of the way from `ink` to `ground`: what a dim letter is drawn in on either kind of ground.
fn dimmed(ink: Rgb, ground: Rgb) -> Rgb {
    let part = |from: u8, to: u8| (f32::from(from) + (f32::from(to) - f32::from(from)) * 0.34).round() as u8;
    Rgb { r: part(ink.r, ground.r), g: part(ink.g, ground.g), b: part(ink.b, ground.b) }
}

/// Nothing to draw: a plain blank.
fn blank(cell: &GridCell) -> bool {
    matches!(cell.c, ' ' | '\t' | '\0')
        && cell.bg == Color::Named(NamedColor::Background)
        && !cell.flags.intersects(Flags::INVERSE | Flags::ALL_UNDERLINES | Flags::STRIKEOUT)
        && cell.zerowidth().is_none()
}

impl Screen {
    /// The screen that the escape sequences of `moment` draw, on a terminal of its own, in the colours of `palette`.
    pub fn of(moment: &Moment, palette: &TermPalette) -> Screen {
        let cols = usize::from(moment.cols).clamp(2, usize::from(MOST_COLS));
        let lines = usize::from(moment.rows).clamp(1, usize::from(MOST_ROWS));
        let mut term = Term::new(crate::osc::emulator(0, Osc52::CopyPaste), &Size(cols, lines), VoidListener);
        Processor::<StdSyncHandler>::new().advance(&mut term, moment.screen.as_bytes());
        let colors = term.colors();
        let rows = (0..lines).map(|line| row_of(&term.grid()[Line(line as i32)], cols, palette, colors)).collect();
        // A program may have set its own colour for the text (`OSC 10`), which the escape sequences of the moment say again.
        let ink = palette.resolve(Color::Named(NamedColor::Foreground), colors);
        Screen { cols, rows, ink }
    }
}

fn row_of(row: &GridRow<GridCell>, cols: usize, palette: &TermPalette, colors: &Colors) -> Row {
    let mut out = Row::default();
    let end = (0..cols).rev().find(|&col| !blank(&row[Column(col)])).map_or(0, |col| col + 1);
    // The stretch of cells that has a colour behind it now: where it began and what the colour is.
    let mut fill: Option<(usize, Rgb)> = None;
    for col in 0..end {
        let cell = &row[Column(col)];
        let spacer = cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER);
        let hidden = cell.flags.contains(Flags::HIDDEN);
        let mut ink = palette.resolve(cell.fg, colors);
        let mut ground = palette.resolve(cell.bg, colors);
        let mut coloured = cell.bg != Color::Named(NamedColor::Background);
        if cell.flags.contains(Flags::INVERSE) {
            std::mem::swap(&mut ink, &mut ground);
            coloured = true;
        }
        if cell.flags.contains(Flags::DIM) {
            ink = dimmed(ink, if coloured { ground } else { palette.bg });
        }
        if hidden {
            ink = ground;
        }

        let mut letter = if spacer || hidden || cell.c.is_control() { ' ' } else { cell.c };
        if letter != ' ' && crate::blocks::handles(letter) {
            out.shapes.push(Shape { col, letter, ink });
            letter = ' ';
        }
        let before = out.text.len();
        out.text.push(letter);
        if !spacer && !hidden {
            out.text.extend(cell.zerowidth().into_iter().flatten());
        }
        let bytes = out.text.len() - before;
        let look = Look {
            ink,
            bold: cell.flags.contains(Flags::BOLD),
            italic: cell.flags.contains(Flags::ITALIC),
            underline: cell.flags.intersects(Flags::ALL_UNDERLINES),
            strike: cell.flags.contains(Flags::STRIKEOUT),
        };
        match out.runs.last_mut() {
            Some((len, last)) if *last == look => *len += bytes,
            _ => out.runs.push((bytes, look)),
        }

        // The colour behind: a stretch of cells of one colour is one fill.
        let behind = coloured.then_some(ground);
        match (fill, behind) {
            (Some((_, colour)), Some(now)) if colour == now => {}
            (open, now) => {
                if let Some((from, colour)) = open {
                    out.fills.push(Fill { col: from, cells: col - from, colour });
                }
                fill = now.map(|colour| (col, colour));
            }
        }
    }
    if let Some((from, colour)) = fill {
        out.fills.push(Fill { col: from, cells: end - from, colour });
    }
    out
}

#[cfg(test)]
#[path = "replay_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "replay_time_tests.rs"]
mod time_tests;
