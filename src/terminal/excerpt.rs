//! What is selected in a Terminal, as a quote (`crate::excerpt`): the words as the selection holds them and, where they lie inside what ONE command that the shell marked typed or printed,
//! which command and which of its lines, so that the quote can show them again while the screen still has them.
//!
//! The rows are read here and nowhere else. What a quote is (its words, its record, how the words are compared with rows) is `crate::excerpt` and knows no terminal. A line is counted as the
//! words have it, a row that runs into the one below it being one line with it, so that a pane that is made wider or narrower still holds the same lines at the same numbers.

use super::*;
use crate::cmdblocks::{Block, Rows};
use crate::excerpt::{self, Capture, Record, Refusal, Run, Standing};
use alacritty_terminal::event::EventListener;

/// How long a press on a quote waits for the picture that the server sends of the pane (`Terminal::show_excerpt_when_settled`) before it shows the rows that the pane has, and how long the lines
/// that were shown are looked after for a width or a picture that comes late (`Shown`).
const PICTURE_WAITS: Duration = Duration::from_secs(5);

/// A press on a quote that waits for its pane to settle: the quote as the chip holds it, and what the pane is waited for.
pub(super) struct Wait {
    record: Record,
    words: String,
    /// How many pictures had come when it was pressed, where one is on its way (`picture_to_come`): the lines are shown once another has.
    pictures: Option<u64>,
    /// Whether the pane is yet to be drawn: it was out of sight, and the frame that draws it first gives it the size of its space (`laid_out`).
    layout: bool,
    /// What the pane had selected when it was pressed (`shape_of`): a selection that is another one when the pane has settled was made by the person meanwhile, and is not taken over.
    held: Option<(SelectionType, i32)>,
    since: Instant,
}

/// A quote whose lines were shown, looked after for `PICTURE_WAITS` (`Terminal::keep_excerpt_shown`). A pane that is given another width after the lines were selected loses the selection with it
/// (`Term::resize`), and so does a picture that the server sends of it, which begins with a reset of the screen: the second picture that a pane that is drawn in a space of another size is sent (`cede`),
/// a picture that comes late on a slow link. The lines are shown again where one of these took them, unless the person selected something since.
pub(super) struct Shown {
    record: Record,
    words: String,
    /// How many rows apart the ends of the selection that shows the lines are (`shape_of`): what tells it from a selection of the person's, since the places of its ends move up with the output of the pane.
    rows: i32,
    /// How many pictures had come and how big the grid was when the selection was last seen standing (`Terminal::excerpt_footing`): what a selection that is gone is gone with, if it is.
    seen: (u64, usize, usize),
    since: Instant,
}

/// What a selection is, without the places of its ends: its kind, and how many rows apart its two ends are. The places move up as the pane's own output pushes its rows up (`Term::scroll_up` takes the
/// selection with them) and this does not, so it tells a selection that is the same one from another. None where nothing is selected (a click that did not drag selects nothing).
fn shape_of<T: EventListener>(term: &Term<T>) -> Option<(SelectionType, i32)> {
    let selection = term.selection.as_ref()?;
    let range = selection.to_range(term)?;
    Some((selection.ty, range.end.line.0 - range.start.line.0))
}

/// Selects the rows from `top` to `bottom`, whole, as a triple click would.
fn select_lines<T: EventListener>(term: &mut Term<T>, top: i32, bottom: i32) {
    let last = term.grid().last_column();
    let mut selection = Selection::new(SelectionType::Lines, Point::new(Line(top), Column(0)), Side::Left);
    selection.update(Point::new(Line(bottom), last), Side::Right);
    term.selection = Some(selection);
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
/// one run of it from another), or where it is not inside the output of one command, or the command's own words. What stands past the last row with words in it is blank and does not count. The run says
/// whether another run of its command began near it (`Run::twin`): that is told now, while the pane has both, and no picture that comes later can tell it.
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
    let digest = excerpt::digest(&command);
    let twin = has_twin(term, blocks, block, digest);
    Some(Run {
        started,
        digest,
        part,
        first: lines_before(rows, span.0, range.start.line) + 1,
        lines: 1,
        command: excerpt::kept_command(&command),
        exit: block.exit,
        twin,
        // A run that has no name now is one that its pane saw begin without one, and it is said so: the picture of a server that names its runs later holds that run unnamed, and any run it names is another.
        serial: Some(block.serial.unwrap_or(excerpt::UNNAMED)),
        cwd: block.cwd.clone(),
        output: output_of(term, block),
    })
}

/// What all the lines that `block` printed come to (`Run::output`), as whole lines, without the blanks that end them and the empty lines that end the output. None where the shell has not said how the command
/// ended (a run that is going prints more, and what a quote or a picture holds of it is not all of it) and where it printed nothing.
fn output_of<T: EventListener>(term: &Term<T>, block: &Block) -> Option<u64> {
    block.exit?;
    let text = block.output_text(term)?;
    let lines: Vec<&str> = text.split('\n').map(str::trim_end).collect();
    Some(excerpt::digest(&lines.join("\n")))
}

/// Whether `block` printed other lines than the run of a quote did, where both are known (`Run::output`).
fn printed_other_lines<T: EventListener>(term: &Term<T>, run: &Run, block: &Block) -> bool {
    run.output.is_some_and(|mine| output_of(term, block).is_some_and(|theirs| mine != theirs))
}

/// The selection of `term` as a quote: its words, and the place of them where the shell marks tell one. `blocks` are the blocks of `term`'s rows as they are now.
pub(super) fn capture_in<T: EventListener>(term: &Term<T>, blocks: &Blocks, pane: u32, project: Option<String>, now: u64) -> Result<Capture, Refusal> {
    let raw = selected_text(term).ok_or(Refusal::Nothing)?;
    Capture::new(&raw, Record { pane, run: run_of(term, blocks), project, at: now })
}

/// Whether another run of the command that has the words `digest` began so near `block` that nothing tells the two apart by a moment: within twice what two hearers of one shell may put apart
/// (`HEARD_APART_MS`), for a run that began that far from this one by the clock of the pane can have the moment of the server's clock within the reach of this one's.
fn has_twin<T: EventListener>(term: &Term<T>, blocks: &Blocks, block: &Block, digest: u64) -> bool {
    let Some(started) = block.started else { return false };
    blocks.started_near(started, 2 * HEARD_APART_MS).any(|other| !std::ptr::eq(other, block) && excerpt::digest(&other.command_text(term)) == digest)
}

/// How far apart, at the most, two hearers of one shell put the moment that the same command began. The pane and the server that sends its picture each stamp it by their own clock when the shell says
/// so (`osc::Taps`), so a quote that the pane made before a picture carries the pane's moment and the picture the server's. Well under the time between two runs of a command that a person makes, and
/// it is only given to a quote that a picture came after (`apart_for`).
const HEARD_APART_MS: u64 = 250;

/// How far apart the moments of one run may be for the quote taken at `taken`, when the last picture of its pane came at `picture` (`Sink::restored_at`): none for a quote that was taken after
/// the last picture, or where none has come, for then the moment in it is the one that the rows of the pane have, to the millisecond, and another run of the same command that began soon after
/// is another run.
fn apart_for(taken: u64, picture: Option<u64>) -> u64 {
    if picture.is_some_and(|at| at >= taken) { HEARD_APART_MS } else { 0 }
}

/// The block that the run of a quote is: the one that began at the moment the quote has. Where the quote may carry the moment of another clock (`apart`), and no block began at it, the only block that began within that of it
/// and whose command has the words that the quote's has; never one of two, for then nothing says which run it was. Nor for a quote of a run that had a twin when it was quoted (`Run::twin`), whether or not the twin is
/// still there: after a clear, or a history that let one of the two go, the one that is left may be the twin and not the run, and the moment of it is no proof either way. Nor a block that has a twin of its own in these
/// rows, though the other is further from the quote's moment: a quote of a run that had none would have been told so. A quote that is refused this way is found by its own moment, and by none other.
///
/// A name (`Run::serial`) refuses and never finds: where the quote and a block both have one and they are not the same, the block is another run, however near its moment is, and it is not the run at its exact moment
/// either. So a run of the same command that began just after a clear that erased the quoted one is not taken for it where two clocks put them together. The same name is no proof of anything: it is a count that the
/// window and the server keep apart and that can be out of step (`osc::Names`), and a quote is never shown at a run because of it, so it finds no run that its moment and its command would not and no run beyond the
/// reach of two clocks. A run that its pane saw without a name (`excerpt::UNNAMED`) is not a run that a server named: a name is given when a run begins and never after, so a server that began to name its runs
/// between a quote and a clear (a pane handed over to a build that names) holds no run that it named as the quoted one. That holds only where the pane's scanner is in step with the server's from the start: a pane that
/// a window asked for is told the name that its runs begin from before its shell speaks (`Server::name_for_the_maker`), and one that it attached to is sent it with the picture (`Taps::seed`); without that a
/// run that the server named is seen unnamed, and every quote is refused at the picture that holds it. Where the quote has no word for it (a record of an earlier build) or the block has no name (a server of an
/// earlier build), the moments decide as they did.
///
/// A server of an earlier build gives no names, and there a run that began after a clear that erased the quoted one, and says the same command within the reach of two clocks, is the only candidate. What else the quote
/// knows of its run refuses it the same way (`another_run`): where that run was typed in another folder or ended another way, it is not the quoted one, and where it printed other lines (`Run::output`) it is not shown
/// for it (`standing_by`). Where all of these are the same too, nothing in such a picture tells a repeat of the command a moment after the erased run from the quoted run as another clock heard it, and the repeat
/// is taken for it, as it was: two runs of a command that began within the reach of two clocks, one of them erased after the quote was taken, that say the same of everything.
fn block_of<'b, T: EventListener>(term: &Term<T>, blocks: &'b Blocks, run: &Run, apart: u64) -> Option<&'b Block> {
    if let Some(block) = blocks.started_at(run.started) {
        return (!another_run(run, block)).then_some(block);
    }
    if apart == 0 || run.twin {
        return None;
    }
    // First require an unambiguous match without what refuses a block: that can only veto it, never make a second candidate of the one.
    let mut near = blocks.started_near(run.started, apart).filter(|block| excerpt::digest(&block.command_text(term)) == run.digest);
    let only = near.next()?;
    (near.next().is_none() && !another_run(run, only) && !has_twin(term, blocks, only, run.digest)).then_some(only)
}

/// Whether what a quote knows of its run says that `block` is another run, though the moment and the command are the quote's: it has another name than the quote's (`Run::serial`), was typed in another folder
/// (`Run::cwd`) or ended another way (`Run::exit`). Each counts only where both say, and none of them ever says that a block is the run: a block is shown for a quote because its moment and its command are the quote's
/// and nothing here refuses it.
fn another_run(run: &Run, block: &Block) -> bool {
    let named = run.serial.zip(block.serial).is_some_and(|(mine, theirs)| mine != theirs);
    let ended = run.exit.zip(block.exit).is_some_and(|(mine, theirs)| mine != theirs);
    let moved = run.cwd.as_deref().zip(block.cwd.as_deref()).is_some_and(|(mine, theirs)| !same_folder(mine, theirs));
    named || ended || moved
}

/// Whether two ways of saying a folder are one folder. The window and the server that sends its picture may be on two kinds of computer, which read the same words of a shell into a drive of Windows their own
/// ways (`marks::drive_folder`, `marks::unix_drive_folder`), and a folder is said as often with its last separator as without it. A folder that is not known to be another is not one.
fn same_folder(mine: &str, theirs: &str) -> bool {
    // A remote Unix shell can distinguish case and use a backslash in a folder name.
    // Only fold those differences when at least one path explicitly names a Windows drive.
    let drive = |path: &str| {
        let bytes = path.strip_prefix('/').unwrap_or(path).as_bytes();
        matches!(bytes, [letter, b':', ..] if letter.is_ascii_alphabetic())
    };
    if !drive(mine) && !drive(theirs) {
        return mine.trim_end_matches('/') == theirs.trim_end_matches('/');
    }
    let plain = |folder: &str| {
        let folder = crate::marks::drive_folder(folder).or_else(|| crate::marks::unix_drive_folder(folder)).unwrap_or_else(|| folder.to_string());
        folder.replace('\\', "/").trim_end_matches('/').to_ascii_lowercase()
    };
    plain(mine) == plain(theirs)
}

/// `standing_by` for a quote whose moment is the one that the rows of the pane have, to the millisecond.
#[cfg(test)]
pub(super) fn standing_in<T: EventListener>(term: &Term<T>, blocks: &Blocks, record: &Record, text: &str) -> Standing {
    standing_by(term, blocks, record, text, 0)
}

/// Whether the lines that a quote was taken from are in `term` now, and where: the command is still on the screen (its time of beginning and its words are the record's) and the rows that were
/// its lines say what the quote says. Anything else is a reason that the quote cannot be shown again, and it is never pointed at other rows. `apart` is how far the quote's moment may be from the one the
/// rows have (`block_of`).
pub(super) fn standing_by<T: EventListener>(term: &Term<T>, blocks: &Blocks, record: &Record, text: &str, apart: u64) -> Standing {
    let Some(run) = record.run.as_ref() else { return Standing::Unmarked };
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return Standing::Hidden;
    }
    let Some(block) = block_of(term, blocks, run, apart) else { return Standing::Gone };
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
    if !excerpt::fits(&rows, text) {
        return Standing::Changed;
    }
    // On reconnect, an unnamed repeat can have the exact time of the erased run when the clocks differ by the interval between runs.
    // Compare completed output in that case too. A quote taken while the command was printing has no final output to compare.
    let unnamed_picture = apart != 0 && block.serial.is_none();
    if (unnamed_picture || block.started != Some(run.started)) && printed_other_lines(term, run, block) {
        return Standing::Gone;
    }
    Standing::Here { top: top.0, bottom: bottom.0 }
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

    /// Whether the lines that `record` says the words `text` were taken from are in this pane now (see `standing_by`). A pane that let go of most of its history while it was out of sight
    /// (`lighten`) and holds as many lines as it keeps then cannot say that lines are gone, only that they are not among those it holds: the server has the rest, and the pane asks for it when it
    /// is shown again (`restore`).
    pub fn excerpt_standing(&self, record: &Record, text: &str) -> Standing {
        let term = self.term.lock();
        let blocks = self.blocks(&term);
        match standing_by(&term, &blocks, record, text, self.heard_apart(record)) {
            Standing::Gone | Standing::Changed if self.light && history_was_cut(term.history_size()) => Standing::Light,
            standing => standing,
        }
    }

    /// How far the moment of `record`'s run may be from the one that the rows of the pane have (`apart_for`): the pane stamped the run itself, or took the server's stamp from a picture, and a picture that
    /// came after the quote was taken may have put the other clock's stamp on it.
    fn heard_apart(&self, record: &Record) -> u64 {
        apart_for(record.at, self.sink.restored_at())
    }

    /// How many pictures of the pane have come, when showing the pane now brings its older lines back from the server (`restore`): that picture begins with a reset of the screen, which takes a
    /// selection and the place that the pane is scrolled to with it, so lines that are to be shown wait for it (`show_excerpt_when_settled`). None where no picture is on its way.
    pub fn picture_to_come(&self) -> Option<u64> {
        (self.light && self.restore_asks(history_was_cut(self.history()))).then(|| self.sink.restores())
    }

    /// `show_excerpt_of` for a pane that is not settled: nothing is shown yet. A pane that `picture_to_come` spoke of waits for `pictures` to be passed, which is the whole of what the server has of it,
    /// or, where none comes, `PICTURE_WAITS`. A pane that was out of sight (`layout`) waits for the frame that draws it first: the size that it takes there is the one of its space, and a pane that
    /// takes another width loses its selection with it (`Term::resize`), so what was selected before that frame would be gone from it. The rows are looked for again when the pane has settled, and
    /// shown (`show_excerpt_if_settled`); what a width or a picture that comes after that takes away is shown again (`keep_excerpt_shown`).
    pub fn show_excerpt_when_settled(&mut self, record: Record, words: String, pictures: Option<u64>, layout: bool) {
        // The latest press is the one that is looked after: lines that an earlier one showed are not put back over it.
        self.excerpt_shown = None;
        let held = shape_of(&self.term.lock());
        self.excerpt_wait = Some(Wait { record, words, pictures, layout, held, since: Instant::now() });
    }

    /// The pane was drawn in the space that it has (`set_size`, in the frame): a quote that waited for that goes on to wait for what else it needs, or is shown.
    pub fn laid_out(&mut self, cx: &mut Context<Self>) {
        if let Some(wait) = self.excerpt_wait.as_mut() {
            wait.layout = false;
        }
        self.show_excerpt_if_settled(cx);
    }

    /// What `show_excerpt_when_settled` waits for, when it has come: looked at with each look at what the pane was told, and with each frame that draws it. A quote that the settled pane does not
    /// hold is not shown, and the pane is as it was; nor is it where the person selected something while the pane settled, which stays selected. Where nothing is waited for, the lines that were shown
    /// last are looked after (`keep_excerpt_shown`).
    pub(super) fn show_excerpt_if_settled(&mut self, cx: &mut Context<Self>) {
        let Some(wait) = self.excerpt_wait.as_ref() else {
            self.keep_excerpt_shown(cx);
            return;
        };
        let pictured = wait.pictures.is_none_or(|pictures| self.sink.restores() > pictures) || wait.since.elapsed() >= PICTURE_WAITS;
        if wait.layout || !pictured {
            return;
        }
        let Some(Wait { record, words, held, .. }) = self.excerpt_wait.take() else { return };
        let now = shape_of(&self.term.lock());
        if now.is_some() && now != held {
            return;
        }
        if self.show_excerpt_of(&record, &words) {
            cx.notify();
        }
    }

    /// Shows the lines that the quote `record` says, where the pane holds them now (`standing_by`): the rows are selected as a triple click would select them, the command is unfolded where it was
    /// folded, and the pane is scrolled so that the first of the lines is at its top. The rows are looked for and selected while the screen is held once, so that rows that the output of the pane
    /// moved in between are not selected in their place. Where the pane does not hold the lines nothing is changed, a selection of the person's included. Says whether the lines were shown. They are
    /// looked after from then on (`keep_excerpt_shown`).
    pub fn show_excerpt_of(&mut self, record: &Record, words: &str) -> bool {
        let Some(shown) = self.select_quote(record, words) else { return false };
        // The latest press is the one that is shown: an earlier one that still waits for the pane to settle does not come after it.
        self.excerpt_wait = None;
        self.excerpt_shown = Some(shown);
        true
    }

    /// What `show_excerpt_of` does to the pane, and what it is to be looked after by.
    fn select_quote(&mut self, record: &Record, words: &str) -> Option<Shown> {
        let run = record.run.as_ref()?;
        let (top, rows, seen, key) = {
            let mut term = self.term.lock();
            let blocks = self.blocks(&term);
            let Standing::Here { top, bottom } = standing_by(&term, &blocks, record, words, self.heard_apart(record)) else { return None };
            // The fold of the run is kept under the moment that the rows have, which is the quote's own unless a picture put another clock's on the run.
            let key = blocks.block_at(Line(top)).and_then(|block| block.started).unwrap_or(run.started);
            select_lines(&mut term, top, bottom);
            (top, shape_of(&term).map_or(bottom - top, |(_, rows)| rows), self.excerpt_footing(&term), key)
        };
        // Unfolding changes what the pane draws and not its rows, so the selection stands.
        if self.is_folded(key) {
            self.set_folded(key, false);
        }
        self.keep_top(top);
        Some(Shown { record: record.clone(), words: words.to_string(), rows, seen, since: Instant::now() })
    }

    /// What a selection of the pane does not outlive: how many pictures of it have come, and the size of its grid. A new width takes a selection with it (`Term::resize`), and a picture begins with a
    /// reset of the screen.
    fn excerpt_footing(&self, term: &Term<Proxy>) -> (u64, usize, usize) {
        (self.sink.restores(), term.columns(), term.screen_lines())
    }

    /// Lines that were shown (`Shown`) and are not selected now because the pane was given another width, or a picture of it came, since they were last seen standing are shown again, for as long as
    /// `PICTURE_WAITS` goes on from when they were first shown. A selection of the person's in their place, or that the person cleared, or that the program in the pane cleared with a reset of its own,
    /// ends it: it is not taken over. Looked at where `show_excerpt_if_settled` is.
    fn keep_excerpt_shown(&mut self, cx: &mut Context<Self>) {
        let Some(mut shown) = self.excerpt_shown.take() else { return };
        if shown.since.elapsed() >= PICTURE_WAITS {
            return;
        }
        let (seen, shape) = {
            let term = self.term.lock();
            (self.excerpt_footing(&term), shape_of(&term))
        };
        match shape {
            // Still selected, as it was or moved up by the output of the pane: it stands.
            Some((SelectionType::Lines, rows)) if rows == shown.rows => shown.seen = seen,
            // Gone with a width or a picture: the lines are shown again, if the pane holds them still.
            None if seen != shown.seen => {
                if let Some(again) = self.select_quote(&shown.record, &shown.words) {
                    self.excerpt_shown = Some(Shown { since: shown.since, ..again });
                    cx.notify();
                }
                return;
            }
            _ => return,
        }
        self.excerpt_shown = Some(shown);
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod light_tests;

#[cfg(test)]
mod picture_clock_tests;

#[cfg(test)]
mod reconnect_tests;

#[cfg(test)]
mod console_tests;

#[cfg(test)]
mod names_tests;
