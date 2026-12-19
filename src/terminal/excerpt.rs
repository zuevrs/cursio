//! What is selected in a Terminal, as a quote (`crate::excerpt`): the words as the selection holds them and, where they lie inside what ONE command that the shell marked typed or printed,
//! which command and which of its lines, so that the quote can show them again while the screen still has them.
//!
//! The rows are read here and nowhere else. What a quote is (its words, its record, how the words are compared with rows) is `crate::excerpt` and knows no terminal. A line is counted as the
//! words have it, a row that runs into the one below it being one line with it, so that a pane that is made wider or narrower still holds the same lines at the same numbers.

use super::*;
use crate::cmdblocks::{Block, Rows};
use crate::excerpt::{self, Capture, Record, Refusal, Run, Standing};
use alacritty_terminal::event::EventListener;

/// How long a press on a quote waits for the picture that the server sends of the pane (`Terminal::show_excerpt_when_settled`) before it shows the rows that the pane has.
const PICTURE_WAITS: Duration = Duration::from_secs(5);

/// A press on a quote that waits for its pane to settle: the quote as the chip holds it, and what the pane is waited for.
pub(super) struct Wait {
    record: Record,
    words: String,
    /// How many pictures had come when it was pressed, where one is on its way (`picture_to_come`): the lines are shown once another has.
    pictures: Option<u64>,
    /// Whether the pane is yet to be drawn: it was out of sight, and the frame that draws it first gives it the size of its space (`laid_out`).
    layout: bool,
    since: Instant,
}

/// What of `block` the row `from` is in, with the first and the last row of that part: what it printed, or the command as it was typed. A row of the prompt is in neither.
fn place(block: &Block, from: Line) -> Option<(Part, (Line, Line))> {
    if let Some((first, last)) = block.output_range
        && from >= first
        && from <= last
    {
        return Some((Part::Output, (first, last)));
    }
    (from >= block.command_line && from <= block.command_end).then_some((Part::Command, (block.command_line, block.command_end)))
}

/// How many whole lines there are in the rows from `from` up to, and not including, `line`: a row that runs into the one below it is one line with it.
fn lines_before(rows: &impl Rows, from: Line, line: Line) -> usize {
    (from.0..line.0).filter(|&row| !rows.wraps(Line(row))).count()
}

/// The first and the last row of `count` lines that stand after `skip` lines of the rows `span`: none where the rows run out before them.
fn rows_of(rows: &impl Rows, span: (Line, Line), skip: usize, count: usize) -> Option<(Line, Line)> {
    let wanted = skip.checked_add(count).filter(|_| count > 0)?;
    let (mut row, end) = span;
    let (mut index, mut top) = (0usize, None);
    while row <= end {
        let mut last = row;
        while last < end && rows.wraps(last) {
            last = Line(last.0 + 1);
        }
        if index == skip {
            top = Some(row);
        }
        if index + 1 == wanted {
            return top.map(|top| (top, last));
        }
        row = Line(last.0 + 1);
        index += 1;
    }
    None
}

/// Which command, and which of its lines, the selection of `term` lies in: none where the selection is a block of columns, where the shell has not said when the command began (nothing then tells
/// one run of it from another), or where it is not inside the output of one command, or the command's own words. What stands past the last row with words in it is blank and does not count.
fn run_of<T: EventListener>(term: &Term<T>, blocks: &Blocks) -> Option<Run> {
    let range = term.selection.as_ref()?.to_range(term).filter(|range| !range.is_block)?;
    let block = blocks.block_at(range.start.line)?;
    let started = block.started?;
    let (part, span) = place(block, range.start.line)?;
    let rows = term.grid();
    let (_, last_row) = span;
    if range.end.line > last_row && !(last_row.0 + 1..=range.end.line.0).all(|row| rows.blank(Line(row))) {
        return None;
    }
    let command = block.command_text(term);
    Some(Run {
        started,
        digest: excerpt::digest(&command),
        part,
        first: lines_before(rows, span.0, range.start.line) + 1,
        lines: 1,
        command: excerpt::kept_command(&command),
        exit: block.exit,
    })
}

/// The selection of `term` as a quote: its words, and the place of them where the shell marks tell one. `blocks` are the blocks of `term`'s rows as they are now.
pub(super) fn capture_in<T: EventListener>(term: &Term<T>, blocks: &Blocks, pane: u32, project: Option<String>, now: u64) -> Result<Capture, Refusal> {
    let raw = selected_text(term).ok_or(Refusal::Nothing)?;
    Capture::new(&raw, Record { pane, run: run_of(term, blocks), project, at: now })
}

/// Whether the lines that a quote was taken from are in `term` now, and where: the command is still on the screen (its time of beginning and its words are the record's) and the rows that were
/// its lines say what the quote says. Anything else is a reason that the quote cannot be shown again, and it is never pointed at other rows.
pub(super) fn standing_in<T: EventListener>(term: &Term<T>, blocks: &Blocks, record: &Record, text: &str) -> Standing {
    let Some(run) = record.run.as_ref() else { return Standing::Unmarked };
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return Standing::Hidden;
    }
    let Some(block) = blocks.started_at(run.started) else { return Standing::Gone };
    if excerpt::digest(&block.command_text(term)) != run.digest {
        return Standing::Gone;
    }
    let span = match run.part {
        Part::Output => block.output_range,
        Part::Command => Some((block.command_line, block.command_end)),
    };
    let found = span.zip(run.first.checked_sub(1)).and_then(|(span, skip)| rows_of(term.grid(), span, skip, run.lines));
    let Some((top, bottom)) = found else { return Standing::Changed };
    let rows = term.bounds_to_string(Point::new(top, Column(0)), Point::new(bottom, term.last_column()));
    if excerpt::fits(&rows, text) { Standing::Here { top: top.0, bottom: bottom.0 } } else { Standing::Changed }
}

/// Milliseconds since the epoch, as the shell's marks keep the time of a command.
fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

impl Terminal {
    /// What is selected in the pane, as a quote (`Quote in Thread`): its words as the selection holds them and, where it lies inside one command that the shell marked, which one and which of its
    /// lines. `project` is the folder that the pane works in, where it is known: the quote is asked about before it goes to a Thread of another one.
    pub fn excerpt_of_selection(&self, project: Option<String>) -> Result<Capture, Refusal> {
        let term = self.term.lock();
        let blocks = self.blocks(&term);
        capture_in(&term, &blocks, self.pane_id(), project, now_ms())
    }

    /// Whether the lines that `record` says the words `text` were taken from are in this pane now (see `standing_in`). A pane that let go of most of its history while it was out of sight
    /// (`lighten`) and holds as many lines as it keeps then cannot say that lines are gone, only that they are not among those it holds: the server has the rest, and the pane asks for it when it
    /// is shown again (`restore`).
    pub fn excerpt_standing(&self, record: &Record, text: &str) -> Standing {
        let term = self.term.lock();
        let blocks = self.blocks(&term);
        match standing_in(&term, &blocks, record, text) {
            Standing::Gone | Standing::Changed if self.light && history_was_cut(term.history_size()) => Standing::Light,
            standing => standing,
        }
    }

    /// How many pictures of the pane have come, when showing the pane now brings its older lines back from the server (`restore`): that picture begins with a reset of the screen, which takes a
    /// selection and the place that the pane is scrolled to with it, so lines that are to be shown wait for it (`show_excerpt_when_settled`). None where no picture is on its way.
    pub fn picture_to_come(&self) -> Option<u64> {
        (self.light && self.restore_asks(history_was_cut(self.history()))).then(|| self.sink.restores())
    }

    /// `show_excerpt` for a pane that is not settled: nothing is shown yet. A pane that `picture_to_come` spoke of waits for `pictures` to be passed, which is the whole of what the server has of it,
    /// or, where none comes, `PICTURE_WAITS`. A pane that was out of sight (`layout`) waits for the frame that draws it first: the size that it takes there is the one of its space, and a pane that
    /// takes another width loses its selection with it (`Term::resize`), so what was selected before that frame would be gone from it. The rows are looked for again when the pane has settled, and
    /// shown (`show_excerpt_if_settled`).
    pub fn show_excerpt_when_settled(&mut self, record: Record, words: String, pictures: Option<u64>, layout: bool) {
        self.excerpt_wait = Some(Wait { record, words, pictures, layout, since: Instant::now() });
    }

    /// The pane was drawn in the space that it has (`set_size`, in the frame): a quote that waited for that goes on to wait for what else it needs, or is shown.
    pub fn laid_out(&mut self, cx: &mut Context<Self>) {
        if let Some(wait) = self.excerpt_wait.as_mut() {
            wait.layout = false;
        }
        self.show_excerpt_if_settled(cx);
    }

    /// What `show_excerpt_when_settled` waits for, when it has come: looked at with each look at what the pane was told, and with each frame that draws it. A quote that the settled pane does not
    /// hold is not shown, and the pane is as it was.
    pub(super) fn show_excerpt_if_settled(&mut self, cx: &mut Context<Self>) {
        let Some(wait) = self.excerpt_wait.as_ref() else { return };
        let pictured = wait.pictures.is_none_or(|pictures| self.sink.restores() > pictures) || wait.since.elapsed() >= PICTURE_WAITS;
        if wait.layout || !pictured {
            return;
        }
        let Some(Wait { record, words, .. }) = self.excerpt_wait.take() else { return };
        if let (Standing::Here { top, bottom }, Some(run)) = (self.excerpt_standing(&record, &words), record.run.as_ref()) {
            self.show_excerpt(run.started, top, bottom);
            cx.notify();
        }
    }

    /// Shows the lines from `top` to `bottom` of the command that began at `started`: the command is unfolded where it was folded, the rows are selected as a triple click would select them, and
    /// the pane is scrolled so that the first of them is at its top. The caller has asked `excerpt_standing` first, which is where the rows come from.
    pub fn show_excerpt(&mut self, started: u64, top: i32, bottom: i32) {
        // The latest press is the one that is shown: an earlier one that still waits for the pane to settle does not come after it.
        self.excerpt_wait = None;
        if self.is_folded(started) {
            self.set_folded(started, false);
        }
        {
            let mut term = self.term.lock();
            let last = term.grid().last_column();
            let mut selection = Selection::new(SelectionType::Lines, Point::new(Line(top), Column(0)), Side::Left);
            selection.update(Point::new(Line(bottom), last), Side::Right);
            term.selection = Some(selection);
        }
        self.keep_top(top);
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod light_tests;
