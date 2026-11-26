//! Command blocks: what a shell's marks make of the screen and of what has scrolled off it.
//!
//! A shell that says where its prompts are (`OSC 133`, see `marks`) also says when a command's output began and with what
//! status it ended. So the text is a list of blocks: a prompt, the command typed at it, and what the command printed.
//! This turns the marks into that list and does nothing else: no window, no timer, nothing that runs between two keys.
//! The marks live in the text itself (`marks`), so a block is lost exactly when its rows are, whether they scrolled off
//! the end of the history, were cleared, or are on a screen that is not the one being looked at; and the list is read
//! where a key is pressed or a pointer clicked, which can afford a scan of the rows, and not on every frame (`ticks`
//! reads only the rows in view).
//!
//! A block begins at the row its prompt began on and ends at the last row of its output that is not blank. A command whose
//! shell never said it was done (it was killed, or it is an `ssh` whose far end speaks for itself) ends where the next
//! prompt begins, with no status; the last block that has no end is the one that is running. A prompt that was answered
//! with nothing but Return is no block, but it is still a place to jump to.

use crate::marks::{self, Mark};
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions as _, Grid};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Term, TermMode};
use std::time::Duration;

pub mod command_lens;
pub mod listing_lens;
pub mod long_fold;
pub mod tree_lens;

/// What the rows of a terminal say of themselves, which is all the shape of a block asks of them. The grid is one; a test
/// that wants ten thousand blocks without drawing them is another.
pub trait Rows {
    /// The row goes on in the one below it: a line that was wrapped at the edge.
    fn wraps(&self, line: Line) -> bool;
    /// Nothing is written in the row from this column on.
    fn blank_from(&self, line: Line, column: usize) -> bool;
    /// The last row there is.
    fn bottom(&self) -> Line;
    /// The first row there is, the oldest one the history still has.
    fn top(&self) -> Line;

    /// Nothing is written in the row.
    fn blank(&self, line: Line) -> bool {
        self.blank_from(line, 0)
    }
}

impl Rows for Grid<Cell> {
    fn wraps(&self, line: Line) -> bool {
        self[line][self.last_column()].flags.contains(Flags::WRAPLINE)
    }

    fn blank_from(&self, line: Line, column: usize) -> bool {
        (column..self.columns()).all(|column| matches!(self[line][Column(column)].c, ' ' | '\0'))
    }

    fn bottom(&self) -> Line {
        self.bottommost_line()
    }

    fn top(&self) -> Line {
        self.topmost_line()
    }
}

/// The row a prompt began on. The mark counts the lines the shell fed from the first one of the prompt to the one the
/// command is typed on, and not the rows they were on when it said so: a line that is longer than the window is wide is
/// more than one row, and the same line is more rows in a narrower window than it was and fewer in a wider one. So this
/// goes up that many lines from the one the command is on, and a line is a row with the rows above it that run into it.
///
/// It stops at `floor` (the first row the prompt may begin on: the one after where the mark before it was typed) and not only at the top
/// of the history: a program can print a mark on every row (a link of the kind marks are) that says it began 65,535 lines up, or that
/// stands on a line that never ends, and a walk of all the rows above for each of them is no work for a key press or for a frame.
fn prompt_start(rows: &impl Rows, mark: &Mark, floor: Line) -> Line {
    let top = rows.top().max(floor);
    let mut start = mark.line;
    for line in 0..=mark.up {
        if line > 0 {
            if start <= top {
                break;
            }
            start = Line(start.0 - 1);
        }
        while start > top && rows.wraps(Line(start.0 - 1)) {
            start = Line(start.0 - 1);
        }
    }
    start
}

/// Where each of these prompts began, the oldest first. A prompt cannot begin at or above the row the one before it was
/// typed on, which a mark that says odd things (a prompt of more lines than there are rows between them) would otherwise say.
fn starts(rows: &impl Rows, found: &[Mark]) -> Vec<Line> {
    let mut starts: Vec<Line> = Vec::with_capacity(found.len());
    let mut before: Option<Line> = None;
    for mark in found {
        let floor = before.map_or(rows.top(), |before| Line(before.0 + 1));
        let start = prompt_start(rows, mark, floor);
        starts.push(Line(start.0.min(mark.line.0)));
        before = Some(mark.line);
    }
    starts
}

/// One command, as the shell said it: where it was typed, what it printed, how it ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// The row the prompt began on, which is where the block begins.
    pub prompt_line: Line,
    /// The row the command was typed on, and the column it began at (where the prompt ended).
    pub command_line: Line,
    pub command_column: u16,
    /// The last row of the command, which is a later one than `command_line` when it was long enough to wrap.
    pub command_end: Line,
    /// The first and the last row of what it printed, when it printed any.
    pub output_range: Option<(Line, Line)>,
    /// What the shell said it ended with. `None` when it said nothing: the command is still running, or it never said.
    pub exit: Option<i32>,
    /// When the output began and when the command ended, in milliseconds since the epoch, by the clock of whoever heard it.
    pub started: Option<u64>,
    pub ended: Option<u64>,
    /// The shell has said the command began, and has neither said it is done nor drawn another prompt.
    pub running: bool,
    /// The folder the shell was in at the prompt, when it said.
    pub cwd: Option<String>,
}

impl Block {
    /// The last row of the block.
    pub fn end_line(&self) -> Line {
        self.output_range.map_or(self.command_end, |(_, last)| last)
    }

    /// What it printed, wrapped lines joined as the terminal joins them for a selection.
    pub fn output_text<T: EventListener>(&self, term: &Term<T>) -> Option<String> {
        let (first, last) = self.output_range?;
        Some(term.bounds_to_string(Point::new(first, Column(0)), Point::new(last, term.last_column())))
    }

    /// What was typed, without the prompt in front of it.
    pub fn command_text<T: EventListener>(&self, term: &Term<T>) -> String {
        let last = term.last_column();
        let column = Column(usize::from(self.command_column).min(last.0));
        term.bounds_to_string(Point::new(self.command_line, column), Point::new(self.command_end, last)).trim().to_string()
    }

    /// The selection of the output that the terminal itself works with: whole rows, as three clicks select them.
    pub fn output_selection(&self, last: Column) -> Option<Selection> {
        let (first, end) = self.output_range?;
        let mut selection = Selection::new(SelectionType::Lines, Point::new(first, Column(0)), Side::Left);
        selection.update(Point::new(end, last), Side::Right);
        Some(selection)
    }

    /// The selection of the command, from where it began to where it ends.
    pub fn command_selection(&self, last: Column) -> Selection {
        let column = Column(usize::from(self.command_column).min(last.0));
        let mut selection = Selection::new(SelectionType::Simple, Point::new(self.command_line, column), Side::Left);
        selection.update(Point::new(self.command_end, last), Side::Right);
        selection
    }

    /// Smart output lens detected on this block's output (`OutputLens::Json` or `OutputLens::Stacktrace`).
    #[cfg(test)]
    pub fn lens<T: EventListener>(&self, term: &Term<T>) -> Option<OutputLens> {
        let out = self.output_text(term)?;
        detect_lens(&out)
    }

    /// Packages a failed block (`exit != Some(0)`) with its command, exit code, working directory,
    /// and last 50 lines of output for sending to a Chat pane.
    pub fn package_error<T: EventListener>(&self, term: &Term<T>, fallback_cwd: Option<&str>) -> Option<String> {
        let exit = self.exit.filter(|&code| code != 0)?;
        let cmd = self.command_text(term);
        let out = self.output_text(term);
        let cwd = self.cwd.as_deref().or(fallback_cwd);
        Some(package_error_for_agent(&cmd, exit, cwd, out.as_deref()))
    }

    /// The words that go on an agent's line for a failed block (`exit.is_some_and(|code| code != 0)`): its command, working
    /// directory if known, exit code, and the last 60 lines / 4 KB of output in a fenced block (`ask::text_for`, the one
    /// function that makes what a door puts on the line).
    pub fn diagnostic_for_agent<T: EventListener>(&self, term: &Term<T>, fallback_cwd: Option<&str>) -> Option<String> {
        let exit_code = self.exit.filter(|&code| code != 0)?;
        let command = self.command_text(term);
        let output = self.output_text(term);
        let folder = self.cwd.as_deref().or(fallback_cwd);
        crate::ask::text_for(crate::ask::Matter::Failed { command: &command, exit_code, folder, output: output.as_deref() })
    }

    /// Whether the prompt of this block spanned more than one row (`prompt_line < command_line`).
    #[cfg(test)]
    pub fn is_multiline_prompt(&self) -> bool {
        self.prompt_line < self.command_line
    }

    /// Builds a collapsed single-line `TransientPrompt` header for this executed block.
    #[cfg(test)]
    pub fn transient_prompt<T: EventListener>(&self, term: &Term<T>, fallback_cwd: Option<&str>) -> TransientPrompt {
        let cmd = self.command_text(term);
        let prefix = if self.prompt_line < self.command_line {
            Some(term.bounds_to_string(
                Point::new(self.prompt_line, Column(0)),
                Point::new(Line(self.command_line.0 - 1), term.last_column()),
            ))
        } else {
            None
        };
        let duration = self.ended.zip(self.started).and_then(|(e, s)| e.checked_sub(s)).map(Duration::from_millis);
        let cwd = self.cwd.as_deref().or(fallback_cwd);
        let status = if self.running {
            Status::Running
        } else if matches!(self.exit, Some(code) if code != 0) {
            Status::Failed
        } else {
            Status::Done
        };
        let mut header = format_transient_prompt(&cmd, cwd, prefix.as_deref(), duration, self.exit);
        header.prompt_line = self.prompt_line;
        header.command_line = self.command_line;
        header.command_end = self.command_end;
        header.status = status;
        header
    }
}

#[cfg(test)]
thread_local! {
    /// How many times the rows of a terminal were read for their blocks on this thread (`Blocks::of`): what a test counts a frame by.
    static SCANS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many scans of all the rows for the blocks this thread has made so far.
#[cfg(test)]
pub(crate) fn scans() -> usize {
    SCANS.with(|scans| scans.get())
}

#[cfg(test)]
thread_local! {
    /// How many blocks the searches of `Blocks::block_at` have looked at on this thread: what a test bounds by the number of blocks, where a clock would have to guess at the machine.
    static LOOKED_AT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many blocks the searches of `Blocks::block_at` on this thread have looked at so far.
#[cfg(test)]
pub(crate) fn looked_at() -> usize {
    LOOKED_AT.with(|looked| looked.get())
}

/// The blocks of a terminal, oldest first, and the places a prompt began, which are more of them: a prompt answered
/// with Return alone is not a block and is a stop all the same.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Blocks {
    list: Vec<Block>,
    prompts: Vec<Line>,
}

impl Blocks {
    /// The blocks that the marks in the rows of this terminal make. A screen of its own (the alternate one: an editor, a
    /// pager) has no prompts, and the blocks of the shell are back when it is left.
    pub fn of<T: EventListener>(term: &Term<T>) -> Blocks {
        if term.mode().contains(TermMode::ALT_SCREEN) {
            return Blocks::default();
        }
        #[cfg(test)]
        SCANS.with(|scans| scans.set(scans.get() + 1));
        Blocks::build(term.grid(), &marks::marks(term))
    }

    /// The blocks that these marks, the oldest first, make over these rows.
    pub fn build(rows: &impl Rows, found: &[Mark]) -> Blocks {
        let starts = starts(rows, found);
        let mut list = Vec::new();
        for (at, mark) in found.iter().enumerate() {
            let next = starts.get(at + 1).copied();
            let limit = match next {
                Some(next) => Line(next.0 - 1),
                None => rows.bottom(),
            };
            // A command that was long wraps over more rows than the one it began on.
            let mut command_end = mark.line;
            while command_end < limit && rows.wraps(command_end) {
                command_end = Line(command_end.0 + 1);
            }
            // It ran when the shell said so; a shell that says only where its prompts are is taken at its word that a
            // command was typed when something is written after the prompt and another prompt came.
            let ran = mark.is_executed();
            let typed = next.is_some() && !rows.blank_from(mark.line, usize::from(mark.column));
            if !ran && !typed {
                continue;
            }
            let first = Line(command_end.0 + 1);
            let mut last = limit;
            while last >= first && rows.blank(last) {
                last = Line(last.0 - 1);
            }
            list.push(Block {
                prompt_line: starts[at],
                command_line: mark.line,
                command_column: mark.column,
                command_end,
                output_range: (first <= last).then_some((first, last)),
                exit: mark.exit,
                started: mark.started,
                ended: mark.ended,
                running: next.is_none() && mark.started.is_some() && !mark.is_finished(),
                cwd: mark.cwd.clone(),
            });
        }
        Blocks { list, prompts: starts }
    }

    /// Whether the shell has said where any prompt is.
    pub fn has_prompts(&self) -> bool {
        !self.prompts.is_empty()
    }

    /// The block that has this row in it, by a binary search: ten thousand blocks are fourteen steps.
    pub fn block_at(&self, line: Line) -> Option<&Block> {
        let after = self.list.partition_point(|block| {
            #[cfg(test)]
            LOOKED_AT.with(|looked| looked.set(looked.get() + 1));
            block.prompt_line <= line
        });
        let block = &self.list[after.checked_sub(1)?];
        (line <= block.end_line()).then_some(block)
    }

    /// The last block that ended and printed anything.
    pub fn last_with_output(&self) -> Option<&Block> {
        self.list.iter().rev().find(|block| !block.running && block.output_range.is_some())
    }

    /// The row the prompt before the one at `top` began on: where a jump back from the top of the view goes.
    pub fn previous_prompt(&self, top: Line) -> Option<Line> {
        let at = self.prompts.partition_point(|start| *start < top);
        at.checked_sub(1).map(|at| self.prompts[at])
    }

    /// The row the prompt after `top` began on.
    pub fn next_prompt(&self, top: Line) -> Option<Line> {
        self.prompts.get(self.prompts.partition_point(|start| *start <= top)).copied()
    }

    /// Returns collapsed `TransientPrompt` headers for all executed blocks in this `Blocks` list.
    /// Any trailing unexecuted active prompt at the bottom of the terminal is not in `self.list` and
    /// remains in full multi-line fidelity.
    #[cfg(test)]
    pub fn transient_prompts<T: EventListener>(&self, term: &Term<T>, fallback_cwd: Option<&str>) -> Vec<TransientPrompt> {
        self.list.iter().map(|block| block.transient_prompt(term, fallback_cwd)).collect()
    }
}

/// The blocks of one terminal, found once for each state of its grid and handed to everyone who asks until the grid moves. A frame with a fold
/// standing asked for them three times (the pane's rows, the strip's ticks, the row that says how many lines are left out) and each ask is a
/// read of every row of the history, with the grid the same for all three (fix104 g3, b335).
///
/// The state is a number, `changed` moves it: whoever writes into the terminal says so, with the terminal's lock held (the sink that parses
/// what a program printed, a resize, the history let go of or taken back, a clear), so that a reader that holds the lock never has a number that
/// belongs to other rows than the ones it sees. A scrolled view, a selection and the focus are no change of the rows and do not say it.
#[derive(Default)]
pub struct Found {
    version: std::sync::atomic::AtomicU64,
    last: std::sync::Mutex<Option<(u64, std::sync::Arc<Blocks>)>>,
}

impl Found {
    /// The rows of the terminal are not what they were: the blocks that were found are not to be given again.
    pub fn changed(&self) {
        self.version.fetch_add(1, std::sync::atomic::Ordering::Release);
    }

    /// The blocks of `term`, which is the terminal this belongs to, locked by the caller: the ones found for the state it is in, or those of a
    /// new read of its rows when it is in another state than the last time. A test run checks every one it gives again against a read, so a
    /// write into the terminal that did not say `changed` is a panic where it is made and not a fold in the wrong place.
    pub fn of<T: EventListener>(&self, term: &Term<T>) -> std::sync::Arc<Blocks> {
        let now = self.version.load(std::sync::atomic::Ordering::Acquire);
        let mut last = self.last.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((version, blocks)) = last.as_ref()
            && *version == now
        {
            #[cfg(test)]
            {
                let counted = scans();
                let fresh = Blocks::of(term);
                SCANS.with(|scans| scans.set(counted));
                assert!(
                    fresh == **blocks,
                    "the rows of a terminal were written into and the writer did not say `Found::changed`: the blocks that were given again are not the blocks of the rows"
                );
            }
            return blocks.clone();
        }
        let blocks = std::sync::Arc::new(Blocks::of(term));
        *last = Some((now, blocks.clone()));
        blocks
    }

    /// The state that the grid is in: a test says which writes move it, and a pane that a fold took to the foot keeps it to know that nothing was
    /// written when the fold goes (`Terminal::set_folded`).
    pub(crate) fn version(&self) -> u64 {
        self.version.load(std::sync::atomic::Ordering::Acquire)
    }
}

/// The part of a block that is selected or copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Output,
    Command,
}

/// How a block ended, as the gutter shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Done,
    Failed,
    Running,
}

/// What can be done with a command block in the terminal view. `AskAgent`, `Rerun`, `Copy` and `More` are the controls that
/// stand on a block (`chips_for`); the others are the rows of the two menus that `Copy` and `More` open (`controls_for`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// "Ask agent": the one chip a failed block keeps while nothing points at it, because it is the next thing to do. It puts
    /// the failed command on the agent's line (`ask::text_for`), and the person adds the words.
    AskAgent,
    /// The command again, at the prompt.
    Rerun,
    /// Opens the list of what can be copied (`CopyOutput`, `CopyCommand`).
    Copy,
    /// Opens the rest (`Controls::more`).
    More,
    CopyCommand,
    CopyOutput,
    SelectOutput,
    /// The block's lens (formatted JSON, folded frames, folded long output), on or off: which one is `Tick::lens`.
    Lens,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::AskAgent => "Ask agent",
            Action::Rerun => "Rerun",
            Action::Copy => "Copy",
            Action::More => "More",
            Action::CopyCommand => "Copy command",
            Action::CopyOutput => "Copy output",
            Action::SelectOutput => "Select output",
            Action::Lens => "Lens",
        }
    }

    /// The name a script finds the control by (a block's own number is added to those that stand on it).
    pub fn probe_id(self) -> &'static str {
        match self {
            Action::AskAgent => "block-fix-agent",
            Action::Rerun => "block-rerun",
            Action::Copy => "block-copy",
            Action::More => "block-more",
            Action::CopyCommand => "block-chip-copy-command",
            Action::CopyOutput => "block-chip-copy-output",
            Action::SelectOutput => "block-chip-select-output",
            Action::Lens => "block-lens",
        }
    }
}

/// The most controls a block shows at once, in whatever state it is: a terminal is quiet by how little it asks the eye to read.
pub const MOST_CONTROLS: usize = 3;

/// The controls that stand on a block, left to right: none while nothing points at it, but for the one next thing to do. A block
/// that failed keeps "Ask agent" (`AskAgent`), when there is an agent to take it; a block that is pointed at has `Copy` and
/// `Rerun` (a block that still runs has nothing to run again), and `More` for the rest. A failed block that has the chip has
/// `Copy` in `More`, so that it never has more than `MOST_CONTROLS`.
pub fn chips_for(status: Status, hovered: bool, has_agent: bool) -> Vec<Action> {
    match (status, hovered) {
        (Status::Failed, false) if has_agent => vec![Action::AskAgent],
        (Status::Failed, true) if has_agent => vec![Action::AskAgent, Action::Rerun, Action::More],
        (Status::Done | Status::Failed, true) => vec![Action::Copy, Action::Rerun, Action::More],
        (Status::Running, true) => vec![Action::Copy, Action::More],
        // At rest a block is its gutter and nothing else.
        (_, false) => Vec::new(),
    }
}

/// What a block holds, as far as what can be done with it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    pub status: Status,
    /// A command was typed at its prompt: there is one to run again and to copy.
    pub has_command: bool,
    /// The command printed something: there is output to copy and to select.
    pub has_output: bool,
    pub lens: Option<OutputLens>,
}

/// The controls of a block: those that stand on it, and the rows of the two menus they open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Controls {
    pub chips: Vec<Action>,
    /// Behind `Copy`: what can be copied, the output first.
    pub copy: Vec<Action>,
    /// Behind `More`: whatever the block can do that is not on it.
    pub more: Vec<Action>,
}

/// What can be copied from a block, the output first.
pub fn copy_rows(has_command: bool, has_output: bool) -> Vec<Action> {
    let mut rows = Vec::with_capacity(2);
    if has_output {
        rows.push(Action::CopyOutput);
    }
    if has_command {
        rows.push(Action::CopyCommand);
    }
    rows
}

/// `chips_for` for a block of which it is known what it holds: a control with nothing behind it is not shown, and what is not
/// on the block is a row of `More` (so that every thing a block could do was in reach, while a block shows at most three).
pub fn controls_for(facts: Facts, hovered: bool, has_agent: bool) -> Controls {
    let Facts { status, has_command, has_output, lens } = facts;
    let can_rerun = has_command && status != Status::Running;
    let copy = copy_rows(has_command, has_output);
    let mut chips = chips_for(status, hovered, has_agent);
    chips.retain(|action| match action {
        Action::Rerun => can_rerun,
        Action::Copy => !copy.is_empty(),
        _ => true,
    });
    let on_block = |action: Action| chips.contains(&action);
    let mut more = Vec::with_capacity(5);
    if status == Status::Failed && !on_block(Action::AskAgent) {
        more.push(Action::AskAgent);
    }
    if can_rerun && !on_block(Action::Rerun) {
        more.push(Action::Rerun);
    }
    if !on_block(Action::Copy) {
        more.extend(&copy);
    }
    if has_output {
        more.push(Action::SelectOutput);
    }
    if lens.is_some() {
        more.push(Action::Lens);
    }
    if more.is_empty() {
        chips.retain(|action| *action != Action::More);
    }
    debug_assert!(chips.len() <= MOST_CONTROLS, "a block shows at most {MOST_CONTROLS} controls: {chips:?}");
    Controls { chips, copy, more }
}

/// What the gutter's mark says of a block when it is rested on, in a few words: how it ended and, when it is known, how long it
/// took (`elapsed::took`). It is where the exit code and the time went when they stopped being chips.
pub fn strip_words(status: Status, exit: Option<i32>, duration: Option<Duration>) -> String {
    let how = match (status, exit) {
        (Status::Running, _) => "Running".to_string(),
        (Status::Failed, Some(code)) => format!("Failed, exit {code}"),
        (Status::Failed, None) => "Failed".to_string(),
        (Status::Done, _) => "Done".to_string(),
    };
    match duration.filter(|time| time.as_millis() >= 100) {
        Some(time) if status != Status::Running => format!("{how} \u{b7} {}", crate::elapsed::took(time)),
        _ => how,
    }
}

/// Formats a completed block's command for safe re-execution at the shell prompt (`command` + `\r`).
/// When `bracketed_paste` is enabled on the terminal, wraps the command in `\x1b[200~...\x1b[201~`
/// before the trailing `\r` so embedded characters cannot execute prematurely.
pub fn rerun_payload(command: &str, bracketed_paste: bool) -> Option<Vec<u8>> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return None;
    }
    let clean: String = trimmed
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|&c| c == '\n' || c == '\t' || !c.is_control())
        .collect();
    if clean.trim().is_empty() {
        return None;
    }
    if bracketed_paste {
        let body = clean.replace('\n', "\r");
        Some(format!("\x1b[200~{body}\x1b[201~\r").into_bytes())
    } else if clean.contains('\n') {
        None
    } else {
        Some(format!("{clean}\r").into_bytes())
    }
}

/// A block whose first row is in view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tick {
    /// The row the block began on.
    pub line: Line,
    /// The row the command was typed on (`OSC 133;B`), and the column it began at.
    pub command_line: Line,
    pub command_column: u16,
    /// The last row of the command.
    pub command_end: Line,
    /// Whether the command rows contain non-blank command text.
    pub has_command: bool,
    pub status: Status,
    pub exit: Option<i32>,
    /// When it began, which a running block's age is taken from.
    pub started: Option<u64>,
    pub duration: Option<Duration>,
    /// Output row range `(first, last)` when the command printed output.
    pub output_range: Option<(Line, Line)>,
    /// Smart output lens of the block: `Json` or `Stacktrace` where the output says so, `Tree` or `Listing` where the command was one that prints one
    /// (`command_lens`), or `Long` for a finished one that is over two screens.
    pub lens: Option<OutputLens>,
}

impl Tick {
    /// What there is on the block to do something with.
    pub fn facts(&self) -> Facts {
        Facts { status: self.status, has_command: self.has_command, has_output: self.output_range.is_some(), lens: self.lens }
    }

    /// The controls on this block while the pointer is on it or is not, and what is behind the two that open lists.
    pub fn controls(&self, hovered: bool, has_agent: bool) -> Controls {
        controls_for(self.facts(), hovered, has_agent)
    }

    /// The first row of the block and the last, as far as the pointer is "on the block": its prompt, what was typed and what it
    /// printed.
    pub fn rows(&self) -> (Line, Line) {
        let last = self.output_range.map_or(self.command_end, |(_, last)| last.max(self.command_end));
        (self.line, last)
    }
}

/// How many rows a prompt may be, for the scan below the view to find the mark of a prompt that begins in it.
const REACH: i32 = 12;

/// The blocks that begin on the rows from `top` to `bottom`: a scan of those rows and a few below them, which is all a
/// frame can afford, and which is what the gutter draws.
pub fn ticks<T: EventListener>(term: &Term<T>, top: Line, bottom: Line) -> Vec<Tick> {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return Vec::new();
    }
    let grid = term.grid();
    let reach = Line((bottom.0 + REACH).min(grid.bottommost_line().0));
    let found = marks::scan(grid, top, reach);
    let starts = starts(grid, &found);
    let mut ticks = Vec::new();
    for (at, mark) in found.iter().enumerate() {
        let start = starts[at];
        if start < top || start > bottom {
            continue;
        }
        let ran = mark.is_executed();
        let later = at + 1 < found.len() || (reach < grid.bottommost_line() && marks::any(grid, Line(reach.0 + 1), grid.bottommost_line()));
        let typed = later && !grid.blank_from(mark.line, usize::from(mark.column));
        if !ran && !typed {
            continue;
        }
        let status = if mark.started.is_some() && !mark.is_finished() && !later {
            Status::Running
        } else if matches!(mark.exit, Some(code) if code != 0) {
            Status::Failed
        } else {
            Status::Done
        };
        let duration = mark.duration();
        let limit = match starts.get(at + 1).copied() {
            Some(next) => Line(next.0 - 1),
            None => grid.bottommost_line(),
        };
        let mut command_end = mark.line;
        while command_end < limit && grid.wraps(command_end) {
            command_end = Line(command_end.0 + 1);
        }
        let has_command = (mark.line.0..=command_end.0).any(|l| {
            let col = if l == mark.line.0 { usize::from(mark.column) } else { 0 };
            !grid.blank_from(Line(l), col)
        });
        let first = Line(command_end.0 + 1);
        let mut last = limit;
        while last >= first && grid.blank(last) {
            last = Line(last.0 - 1);
        }
        let output_range = (first <= last).then_some((first, last));
        let lens = if status != Status::Running {
            output_range.and_then(|(first_out, last_out)| cached_block_lens(term, mark, first_out, last_out))
        } else {
            None
        };
        ticks.push(Tick {
            line: start,
            command_line: mark.line,
            command_column: mark.column,
            command_end,
            has_command,
            status,
            exit: mark.exit,
            started: mark.started,
            duration,
            output_range,
            lens,
        });
    }
    ticks
}

/// Maximum number of trailing output lines included when packaging a failed command block for an agent.
pub const ERROR_TAIL_LINES: usize = 50;

/// Maximum number of trailing output lines included in an `Action::AskAgent` diagnostic payload.
pub const DIAGNOSTIC_TAIL_LINES: usize = 60;

/// Maximum byte budget for the trailing output snippet in an `Action::AskAgent` diagnostic payload.
pub const DIAGNOSTIC_MAX_BYTES: usize = 4096;

/// Smart output lens detected for a command block's output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputLens {
    /// Structured JSON object, array, or newline-delimited JSON objects.
    Json,
    /// Rust, Python, or JavaScript/TypeScript stacktrace with foldable runtime/library frames.
    Stacktrace,
    /// Output of a finished command that is longer than two screens (of the pane it ended in), which folds to its first and last
    /// rows and one row that says how many are left out (`long_fold`). The others read the text; this one is told by its size.
    Long,
    /// Output of `cargo tree`, `npm why`, `pnpm why` or `bun why`, which opens and closes as a tree (`tree_lens`). Told by the command line
    /// (`command_lens`), not by the text, and read only when it is asked for.
    Tree,
    /// Output of `ls -l`, `ls -m`, `eza --git` or `lsd -l`, which shows as a table of name, size, date and git status (`listing_lens`). Told by
    /// the command line (`command_lens`), not by the text, and read only when it is asked for.
    Listing,
}

impl OutputLens {
    pub fn label(self, active: bool) -> &'static str {
        match (self, active) {
            (OutputLens::Json, false) => "Format JSON",
            (OutputLens::Json, true) => "Raw JSON",
            (OutputLens::Stacktrace, false) => "Fold Frames",
            (OutputLens::Stacktrace, true) => "Unfold Frames",
            (OutputLens::Long, false) => "Fold Long Output",
            (OutputLens::Long, true) => "Unfold Long Output",
            (OutputLens::Tree, false) => "Show as Tree",
            (OutputLens::Tree, true) => "Show as Text",
            (OutputLens::Listing, false) => "Show as Table",
            (OutputLens::Listing, true) => "Show as Text",
        }
    }

    pub fn probe_prefix(self) -> &'static str {
        match self {
            OutputLens::Json => "block-lens-json-",
            OutputLens::Stacktrace => "block-lens-fold-",
            OutputLens::Long => "block-lens-long-",
            OutputLens::Tree => "block-lens-tree-",
            OutputLens::Listing => "block-lens-table-",
        }
    }
}

/// Returns the last `max_lines` lines of `output` (preserving line order).
pub fn tail_lines(output: &str, max_lines: usize) -> String {
    if max_lines == 0 {
        return String::new();
    }
    let lines: Vec<&str> = output.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct LensCacheKey {
    started: Option<u64>,
    ended: Option<u64>,
    exit: Option<i32>,
    column: u16,
    span_rows: i32,
    edge_hash: u64,
    /// The command that was typed (its first row from where it began), which the lenses of a program (`command_lens`) are told by: the same
    /// output of another command is not the same block.
    command_hash: u64,
    /// How tall the pane was when the block ended (`frozen_screen_rows`): "longer than two screens" is said of that, so a pane
    /// that is resized later keeps the verdict, and a reflow, which changes `span_rows`, asks again.
    screen_rows: usize,
}

#[derive(Default)]
struct LensCache {
    entries: std::collections::HashMap<LensCacheKey, Option<OutputLens>>,
    order: std::collections::VecDeque<LensCacheKey>,
    hits: usize,
    misses: usize,
}

static LENS_CACHE: std::sync::LazyLock<std::sync::Mutex<LensCache>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(LensCache::default()));

fn hash_row_edges<T: EventListener>(term: &Term<T>, first_out: Line, last_out: Line) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let grid = term.grid();
    let cols = grid.columns();
    for line in [first_out, last_out] {
        let row = &grid[line];
        for col in 0..cols {
            row[Column(col)].c.hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// A hash of the first row of the command typed at the prompt of `mark`, from where it began: the cells are read, and no text is made of them.
fn hash_command_row<T: EventListener>(term: &Term<T>, mark: &Mark) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let grid = term.grid();
    let row = &grid[mark.line];
    for col in usize::from(mark.column)..grid.columns() {
        row[Column(col)].c.hash(&mut hasher);
    }
    hasher.finish()
}

/// The first row of the command typed at the prompt of `mark`, as text: from where the command began to the end of the row.
fn command_row<T: EventListener>(term: &Term<T>, mark: &Mark) -> String {
    let last = term.last_column();
    let from = Column(usize::from(mark.column).min(last.0));
    term.bounds_to_string(Point::new(mark.line, from), Point::new(mark.line, last))
}

fn cached_block_lens<T: EventListener>(
    term: &Term<T>,
    mark: &Mark,
    first_out: Line,
    last_out: Line,
) -> Option<OutputLens> {
    let screen_rows = frozen_screen_rows(mark, term.screen_lines());
    let key = LensCacheKey {
        started: mark.started,
        ended: mark.ended,
        exit: mark.exit,
        column: mark.column,
        span_rows: last_out.0 - first_out.0,
        edge_hash: hash_row_edges(term, first_out, last_out),
        command_hash: hash_command_row(term, mark),
        screen_rows,
    };
    if let Ok(mut cache) = LENS_CACHE.lock()
        && let Some(&cached) = cache.entries.get(&key)
    {
        cache.hits += 1;
        return cached;
    }
    let sample_end = Line(last_out.0.min(first_out.0 + 200));
    let text = term.bounds_to_string(Point::new(first_out, Column(0)), Point::new(sample_end, term.last_column()));
    // What the text says wins: a long JSON document or stacktrace keeps its own lens. Then what the command was (a tree, a listing), which is
    // told by the program and not read from the text, and last how long the output is (a long tree has the tree, not the fold).
    let detected = detect_lens(&text)
        .or_else(|| command_lens::lens_of(&command_row(term, mark)))
        .or_else(|| long_lens(mark, first_out, last_out, screen_rows));
    if let Ok(mut cache) = LENS_CACHE.lock() {
        cache.misses += 1;
        if !cache.entries.contains_key(&key) {
            while cache.entries.len() >= 256 {
                if let Some(old) = cache.order.pop_front() {
                    cache.entries.remove(&old);
                } else {
                    break;
                }
            }
            cache.order.push_back(key);
        }
        cache.entries.insert(key, detected);
    }
    detected
}

#[cfg(test)]
fn lens_cache_stats() -> (usize, usize) {
    LENS_CACHE.lock().map(|c| (c.hits, c.misses)).unwrap_or((0, 0))
}

/// How tall the pane was for each block that has been looked at once it had ended: the pane that the output ended in, which a
/// later resize does not change (`long_fold::Seen`).
static LONG_SEEN: std::sync::LazyLock<std::sync::Mutex<long_fold::Seen>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(long_fold::Seen::default()));

fn long_id(started: Option<u64>, ended: Option<u64>, exit: Option<i32>) -> long_fold::BlockId {
    long_fold::BlockId { started, ended, exit }
}

/// The shell said a command is over, in a pane of `rows` rows: that is the screen its output is measured against, whenever the
/// block is looked at (a block that is looked at first much later, after its pane was resized, is measured against the pane as it is
/// then, `frozen_screen_rows`).
pub fn note_block_ended(started: Option<u64>, ended: u64, exit: Option<i32>, rows: usize) {
    // A block that has no start has no lens of this kind to measure.
    if started.is_none() {
        return;
    }
    if let Ok(mut seen) = LONG_SEEN.lock() {
        seen.screen_rows(long_id(started, Some(ended), exit), rows.max(1));
    }
}

/// The height of the pane that this finished block is measured against: the one `note_block_ended` was told, or the pane's own
/// height now, which is then kept.
fn frozen_screen_rows(mark: &Mark, now: usize) -> usize {
    let now = now.max(1);
    match LONG_SEEN.lock() {
        Ok(mut seen) => seen.screen_rows(long_id(mark.started, mark.ended, mark.exit), now),
        Err(_) => now,
    }
}

/// The lens of a block whose output is more than two screens of the pane it ended in, where no other lens reads it. A block the
/// shell did not say when its output began has no name that a fold can be kept under, so it has none.
fn long_lens(mark: &Mark, first_out: Line, last_out: Line, screen_rows: usize) -> Option<OutputLens> {
    mark.started?;
    let rows = usize::try_from(last_out.0 - first_out.0 + 1).ok()?;
    long_fold::fold_plan(rows, screen_rows).map(|_| OutputLens::Long)
}

fn longest_backtick_run(text: &str) -> usize {
    let mut best = 0;
    let mut cur = 0;
    for b in text.bytes() {
        if b == b'`' {
            cur += 1;
            if cur > best {
                best = cur;
            }
        } else {
            cur = 0;
        }
    }
    best
}

fn format_inline_code(text: &str) -> String {
    let run = longest_backtick_run(text);
    if run == 0 {
        format!("`{text}`")
    } else {
        let ticks = "`".repeat(run + 1);
        let pad = if text.starts_with('`') || text.ends_with('`') { " " } else { "" };
        format!("{ticks}{pad}{text}{pad}{ticks}")
    }
}

/// Packages a failed command block's command, exit code, working directory, and last 50 lines of output
/// into a prompt ready to send to a Chat pane or coding agent.
pub fn package_error_for_agent(
    command: &str,
    exit_code: i32,
    cwd: Option<&str>,
    output: Option<&str>,
) -> String {
    let cmd = command.trim();
    let mut out = String::new();
    out.push_str("Fix this failed terminal command:\n");
    let cmd_display = if cmd.is_empty() { "(unknown)" } else { cmd };
    out.push_str(&format!("- Command: {}\n", format_inline_code(cmd_display)));
    out.push_str(&format!("- Exit code: {exit_code}\n"));
    if let Some(dir) = cwd.map(str::trim).filter(|d| !d.is_empty()) {
        out.push_str(&format!("- Folder: {}\n", format_inline_code(dir)));
    }
    if let Some(raw) = output {
        let tail = tail_lines(raw.trim_end(), ERROR_TAIL_LINES);
        if !tail.trim().is_empty() {
            let fence = "`".repeat(longest_backtick_run(&tail).max(2) + 1);
            out.push_str("\nOutput (last 50 lines):\n");
            out.push_str(&fence);
            out.push('\n');
            out.push_str(&tail);
            out.push('\n');
            out.push_str(&fence);
        }
    }
    out
}

/// Returns up to the last `max_lines` lines of `output`, bounded to at most `max_bytes` UTF-8 bytes from the end.
pub fn tail_lines_and_bytes(output: &str, max_lines: usize, max_bytes: usize) -> String {
    if max_lines == 0 || max_bytes == 0 {
        return String::new();
    }
    let tail = tail_lines(output.trim_end(), max_lines);
    if tail.len() <= max_bytes {
        return tail;
    }
    let mut start = tail.len() - max_bytes;
    while start < tail.len() && !tail.is_char_boundary(start) {
        start += 1;
    }
    tail[start..].to_string()
}

/// Formats a concise diagnostic payload for `Action::AskAgent` containing the command,
/// working directory (if known), exit code, and up to the last 60 lines / 4 KB of output in a fenced block.
pub fn format_diagnostic_for_agent(
    command: &str,
    exit_code: i32,
    cwd: Option<&str>,
    output: Option<&str>,
) -> String {
    let cmd = command.trim();
    let mut out = String::new();
    out.push_str("Fix this failed terminal command:\n");
    let cmd_display = if cmd.is_empty() { "(unknown)" } else { cmd };
    out.push_str(&format!("- Command: {}\n", format_inline_code(cmd_display)));
    if let Some(dir) = cwd.map(str::trim).filter(|d| !d.is_empty()) {
        out.push_str(&format!("- Folder: {}\n", format_inline_code(dir)));
    }
    out.push_str(&format!("- Exit code: {exit_code}\n"));
    if let Some(raw) = output {
        let snippet = tail_lines_and_bytes(raw, DIAGNOSTIC_TAIL_LINES, DIAGNOSTIC_MAX_BYTES);
        if !snippet.trim().is_empty() {
            let fence = "`".repeat(longest_backtick_run(&snippet).max(2) + 1);
            out.push_str("\nOutput (last 60 lines / 4 KB):\n");
            out.push_str(&fence);
            out.push('\n');
            out.push_str(&snippet);
            out.push('\n');
            out.push_str(&fence);
        }
    }
    out
}

/// Inspects a command block's output text and returns the applicable smart lens, if any.
pub fn detect_lens(output: &str) -> Option<OutputLens> {
    let trimmed = output.trim();
    if trimmed.is_empty() {
        return None;
    }
    if is_structured_json(trimmed) {
        return Some(OutputLens::Json);
    }
    if is_stacktrace(trimmed) {
        return Some(OutputLens::Stacktrace);
    }
    None
}

/// Applies `lens` to `output`, returning pretty-printed JSON, a stacktrace with folded library frames, or long output with its
/// middle left out.
pub fn apply_lens(output: &str, lens: OutputLens) -> String {
    match lens {
        OutputLens::Json => format_json_lens(output).unwrap_or_else(|| output.trim().to_string()),
        OutputLens::Stacktrace => fold_stacktrace_frames(output),
        OutputLens::Long => long_fold::folded_text(output),
        // The text of what the window draws for them, for what asks for a lens as text (a script). The window draws the tree itself, a line to press
        // for each branch, from `tree_lens::parse`.
        OutputLens::Tree => tree_lens::parse(output).map_or_else(|| tree_lens::NOT_A_TREE.to_string(), |tree| tree.text(&tree.closed_at_first())),
        OutputLens::Listing => listing_lens::parse(output).map_or_else(|| listing_lens::NOT_A_LISTING.to_string(), |table| table.text()),
    }
}

fn is_structured_json(trimmed: &str) -> bool {
    if ((trimmed.starts_with('{') && trimmed.ends_with('}'))
        || (trimmed.starts_with('[') && trimmed.ends_with(']')))
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed)
    {
        return val.is_object() || val.is_array();
    }
    let non_empty: Vec<&str> = trimmed.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if non_empty.len() >= 2
        && non_empty.iter().all(|line| {
            ((line.starts_with('{') && line.ends_with('}')) || (line.starts_with('[') && line.ends_with(']')))
                && serde_json::from_str::<serde_json::Value>(line).is_ok()
        })
    {
        return true;
    }
    false
}

/// Formats structured JSON (either a single JSON document or newline-delimited JSON objects) with indentation.
pub fn format_json_lens(output: &str) -> Option<String> {
    let trimmed = output.trim();
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed)
        && (val.is_object() || val.is_array())
    {
        return serde_json::to_string_pretty(&val).ok();
    }
    let non_empty: Vec<&str> = trimmed.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if non_empty.is_empty() {
        return None;
    }
    let mut formatted = Vec::with_capacity(non_empty.len());
    for line in non_empty {
        let val: serde_json::Value = serde_json::from_str(line).ok()?;
        if !val.is_object() && !val.is_array() {
            return None;
        }
        formatted.push(serde_json::to_string_pretty(&val).ok()?);
    }
    Some(formatted.join("\n"))
}

fn is_stacktrace(text: &str) -> bool {
    if text.contains("Traceback (most recent call last):") {
        return true;
    }
    if (text.contains("thread '") && text.contains("' panicked at")) || text.contains("stack backtrace:") {
        return true;
    }

    let mut rust_frames = 0usize;
    let mut js_frames = 0usize;
    let mut py_frames = 0usize;

    for line in text.lines() {
        let t = line.trim_start();
        if is_js_frame_line(t) {
            js_frames += 1;
        } else if is_python_frame_line(t) {
            py_frames += 1;
        } else if is_rust_frame_line(t) {
            rust_frames += 1;
        }
    }

    rust_frames >= 2 || js_frames >= 2 || py_frames >= 2
}

fn is_js_frame_line(trimmed: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix("at ") else {
        return false;
    };
    has_line_col_suffix(rest.trim_end_matches(')'))
}

fn is_python_frame_line(trimmed: &str) -> bool {
    trimmed.starts_with("File \"") && trimmed.contains("\", line ")
}

fn is_rust_frame_line(trimmed: &str) -> bool {
    if let Some(rest) = trimmed.strip_prefix("at ") {
        return rest.contains(".rs:") && rest.chars().last().is_some_and(|c| c.is_ascii_digit());
    }
    let digits = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    digits > 0 && trimmed[digits..].starts_with(": ")
}

fn has_line_col_suffix(s: &str) -> bool {
    let mut parts = s.rsplitn(3, ':');
    let Some(col) = parts.next() else { return false };
    let Some(line) = parts.next() else { return false };
    let Some(path) = parts.next() else { return false };
    !path.is_empty()
        && !col.is_empty()
        && col.bytes().all(|b| b.is_ascii_digit())
        && !line.is_empty()
        && line.bytes().all(|b| b.is_ascii_digit())
}

fn is_internal_or_library_frame(line: &str) -> bool {
    let t = line.trim();
    if t.contains("std::panicking::")
        || t.contains("core::panicking::")
        || t.contains("std::sys::backtrace::")
        || t.contains("std::rt::lang_start")
        || t.contains("rust_begin_unwind")
        || t.contains("__rust_end_short_backtrace")
        || t.contains("__rust_try")
        || t.contains("/rustc/")
        || t.contains(".cargo/registry/")
        || t.contains("tokio::runtime::")
    {
        return true;
    }
    if is_js_frame_line(t)
        && (t.contains("node:internal/")
            || t.contains("(internal/")
            || t.contains("node_modules/"))
    {
        return true;
    }
    if is_python_frame_line(t)
        && (t.contains("site-packages/")
            || t.contains("/lib/python")
            || t.contains("<frozen importlib"))
    {
        return true;
    }
    false
}

/// Folds consecutive runtime, standard-library, and third-party dependency frames in a Rust, Python,
/// or JavaScript stacktrace while preserving user frames and error messages.
pub fn fold_stacktrace_frames(output: &str) -> String {
    let lines: Vec<&str> = output.lines().collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut folded_count = 0usize;
    let mut skip_followup_location = false;

    let flush_folded = |out: &mut Vec<String>, count: &mut usize| {
        if *count > 0 {
            out.push(format!("    ... ({} runtime/library frames folded)", *count));
            *count = 0;
        }
    };

    for &line in &lines {
        let trimmed = line.trim();
        if skip_followup_location {
            skip_followup_location = false;
            if (trimmed.starts_with("at ") && (trimmed.contains("/rustc/") || trimmed.contains(".cargo/registry/")))
                || (!trimmed.starts_with("File \"")
                    && !trimmed.starts_with("at ")
                    && line.starts_with("    ")
                    && !is_rust_frame_line(trimmed))
            {
                continue;
            }
        }
        if is_internal_or_library_frame(line) {
            folded_count += 1;
            if is_rust_frame_line(trimmed) || is_python_frame_line(trimmed) {
                skip_followup_location = true;
            }
            continue;
        }
        flush_folded(&mut out, &mut folded_count);
        out.push(line.to_string());
    }
    flush_folded(&mut out, &mut folded_count);
    out.join("\n")
}

// ---- transient prompt collapsing --------------------------------------------

/// Compact single-line representation of a historical command prompt (`❯ <command>` on the left,
/// `cwd · git branch · duration · exit code` on the right).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransientPrompt {
    /// First row of the prompt (`OSC 133;A`).
    pub prompt_line: Line,
    /// Row where the command began (`OSC 133;B`).
    pub command_line: Line,
    /// Last row of the command.
    pub command_end: Line,
    /// Left-hand command summary (`❯ <command>`).
    pub left: String,
    /// Right-hand metadata summary (`cwd · git branch · duration · exit code`).
    pub right: String,
    /// Extracted or fallback working directory label.
    pub cwd: Option<String>,
    /// Extracted or resolved git branch name, if any.
    pub branch: Option<String>,
    /// Formatted duration chip text, if any.
    pub duration: Option<String>,
    /// Exit status of the command, if finished.
    pub exit: Option<i32>,
    /// Execution status of the block.
    pub status: Status,
}

impl TransientPrompt {
    /// Number of prompt/command rows replaced by this transient header.
    pub fn spanned_rows(&self) -> usize {
        (self.command_end.0 - self.prompt_line.0 + 1).max(1) as usize
    }
}

/// Builds a `TransientPrompt` for a visible `Tick` when transient prompt collapsing is enabled.
pub fn transient_tick_header<T: EventListener>(
    term: &Term<T>,
    tick: &Tick,
    fallback_cwd: Option<&str>,
) -> TransientPrompt {
    let last = term.last_column();
    let column = Column(usize::from(tick.command_column).min(last.0));
    let cmd = term
        .bounds_to_string(Point::new(tick.command_line, column), Point::new(tick.command_end, last))
        .trim()
        .to_string();
    let found_marks = marks::scan(term.grid(), tick.command_line, tick.command_line);
    let mark = found_marks.into_iter().next();
    let is_multiline = mark.as_ref().is_some_and(Mark::is_multiline) || tick.line < tick.command_line;
    let prefix = if is_multiline && tick.line < tick.command_line {
        Some(term.bounds_to_string(
            Point::new(tick.line, Column(0)),
            Point::new(Line(tick.command_line.0 - 1), last),
        ))
    } else {
        None
    };
    let mark_cwd = mark.and_then(|m| m.cwd);
    let cwd = mark_cwd.as_deref().or(fallback_cwd);
    let mut header = format_transient_prompt(&cmd, cwd, prefix.as_deref(), tick.duration, tick.exit);
    header.prompt_line = tick.line;
    header.command_line = tick.command_line;
    header.command_end = tick.command_end;
    header.status = tick.status;
    header
}

/// Formats a compact single-line transient prompt header (`❯ <command>` on the left and
/// `cwd · git branch · duration · exit code` on the right).
pub fn format_transient_prompt(
    command: &str,
    cwd: Option<&str>,
    prompt_prefix_text: Option<&str>,
    duration: Option<Duration>,
    exit: Option<i32>,
) -> TransientPrompt {
    let clean_cmd: String = command.split_whitespace().collect::<Vec<_>>().join(" ");
    let left = if clean_cmd.is_empty() {
        "\u{276f}".to_string()
    } else {
        format!("\u{276f} {clean_cmd}")
    };

    let cwd_display = cwd
        .map(shorten_cwd_for_transient)
        .filter(|s| !s.is_empty())
        .or_else(|| prompt_prefix_text.and_then(extract_cwd_from_prompt));

    let branch = prompt_prefix_text.and_then(extract_branch_from_prompt);

    let duration_text = duration.filter(|d| !d.is_zero()).map(crate::elapsed::took);

    let mut right_parts: Vec<String> = Vec::new();
    if let Some(ref c) = cwd_display {
        right_parts.push(c.clone());
    }
    if let Some(ref b) = branch {
        right_parts.push(b.clone());
    }
    if let Some(ref d) = duration_text {
        right_parts.push(d.clone());
    }
    if let Some(code) = exit {
        if code == 0 {
            right_parts.push("exit 0".to_string());
        } else {
            right_parts.push(format!("exit {code}"));
        }
    }

    TransientPrompt {
        prompt_line: Line(0),
        command_line: Line(0),
        command_end: Line(0),
        left,
        right: right_parts.join(" \u{b7} "),
        cwd: cwd_display,
        branch,
        duration: duration_text,
        exit,
        status: match exit {
            Some(code) if code != 0 => Status::Failed,
            _ => Status::Done,
        },
    }
}

fn shorten_cwd_for_transient(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(home) = crate::os_paths::home_var().and_then(|h| h.into_string().ok())
        && !home.is_empty()
        && let Some(rest) = trimmed.strip_prefix(&home)
    {
        if rest.is_empty() || rest == "/" {
            return "~".to_string();
        }
        if rest.starts_with(crate::os_paths::separators()) {
            return format!("~{}", crate::os_paths::with_slashes(rest));
        }
    }
    trimmed.to_string()
}

fn extract_cwd_from_prompt(prefix: &str) -> Option<String> {
    for token in prefix.split_whitespace() {
        let clean = token.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ':' | ','));
        if clean == "~" || clean.starts_with("~/") || clean.starts_with('/') {
            return Some(clean.to_string());
        }
    }
    None
}

fn extract_branch_from_prompt(prefix: &str) -> Option<String> {
    // Match common prompt patterns:
    // 1. Starship: `on  <branch>` or `on <branch>`
    // 2. Powerlevel10k / git symbol: ` <branch>`
    // 3. Pure / oh-my-zsh: `git:(<branch>)` or `(<branch>)`
    let tokens: Vec<&str> = prefix.split_whitespace().collect();
    for (i, &tok) in tokens.iter().enumerate() {
        if let Some(inner) = tok.strip_prefix("git:(").and_then(|s| s.strip_suffix(')'))
            && is_plausible_branch_token(inner)
        {
            return Some(inner.to_string());
        }
        if (tok == "\u{e0a0}" || tok == "\u{f418}")
            && let Some(&next) = tokens.get(i + 1)
        {
            let candidate = clean_branch_token(next);
            if is_plausible_branch_token(candidate) {
                return Some(candidate.to_string());
            }
        }
        if tok == "on"
            && let Some(&next) = tokens.get(i + 1)
        {
            if next == "\u{e0a0}" || next == "\u{f418}" {
                if let Some(&after) = tokens.get(i + 2) {
                    let candidate = clean_branch_token(after);
                    if is_plausible_branch_token(candidate) {
                        return Some(candidate.to_string());
                    }
                }
            } else {
                let candidate = clean_branch_token(next);
                if is_plausible_branch_token(candidate) {
                    return Some(candidate.to_string());
                }
            }
        }
    }
    None
}

fn clean_branch_token(tok: &str) -> &str {
    tok.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ':' | '*' | '+' | '!' | '?'))
}

fn is_plausible_branch_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 120
        && !s.starts_with('/')
        && !s.starts_with('~')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'))
}

#[cfg(test)]
mod found_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod keep_top_tests;
#[cfg(test)]
mod long_tests;
#[cfg(test)]
mod command_lens_tests;
#[cfg(test)]
mod listing_lens_tests;
#[cfg(test)]
mod shaped_tests;
#[cfg(test)]
mod tree_lens_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::osc::{self, Taps};
    use alacritty_terminal::grid::Dimensions;
    use alacritty_terminal::term::Osc52;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

    /// What a test asks of a list of blocks that the window never does: how many, which, how long, and which began where.
    impl Blocks {
        fn len(&self) -> usize {
            self.list.len()
        }

        fn is_empty(&self) -> bool {
            self.list.is_empty()
        }

        fn iter(&self) -> impl Iterator<Item = &Block> {
            self.list.iter()
        }

        fn starting_at(&self, line: Line) -> Option<&Block> {
            let at = self.list.binary_search_by(|block| block.prompt_line.cmp(&line)).ok()?;
            Some(&self.list[at])
        }
    }

    impl Block {
        fn duration(&self) -> Option<Duration> {
            Some(Duration::from_millis(self.ended?.checked_sub(self.started?)?))
        }

        fn failed(&self) -> bool {
            matches!(self.exit, Some(code) if code != 0)
        }
    }

    struct Quiet;
    impl EventListener for Quiet {}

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

    /// A terminal as the window has it, fed with what a shell with integration prints, with a clock that is ours.
    struct Shell {
        term: Term<Quiet>,
        parser: Processor<StdSyncHandler>,
        taps: Taps,
    }

    impl Shell {
        fn new(columns: usize, rows: usize, scrollback: usize) -> Shell {
            let term = Term::new(osc::emulator(scrollback, Osc52::OnlyCopy), &Size(columns, rows), Quiet);
            Shell { term, parser: Processor::new(), taps: Taps::default() }
        }

        fn feed(&mut self, text: &str) {
            osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, text.as_bytes());
        }

        fn at(&mut self, ms: u64) {
            self.taps.now = Some(ms);
        }

        /// A prompt of two lines, with the command typed at it and Return pressed.
        fn prompt(&mut self, command: &str) {
            self.feed(&format!("\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07{command}\r\n"));
        }

        /// A command as a shell says it: typed, started at `from`, printing `output`, ended at `to` with `exit`.
        fn run(&mut self, command: &str, output: &str, exit: i32, from: u64, to: u64) {
            self.prompt(command);
            self.at(from);
            self.feed("\x1b]133;C\x07");
            self.feed(output);
            self.at(to);
            self.feed(&format!("\x1b]133;D;{exit}\x07"));
        }

        fn blocks(&self) -> Blocks {
            Blocks::of(&self.term)
        }

        fn row(&self, line: Line) -> String {
            let grid = self.term.grid();
            (0..grid.columns()).map(|column| grid[line][Column(column)].c).collect::<String>().trim_end().to_string()
        }
    }

    #[test]
    fn a_block_is_the_prompt_the_command_the_output_and_how_it_ended() {
        let mut shell = Shell::new(40, 30, 100);
        shell.feed("\x1b]7;file://localhost/Users/me/my%20proj\x07");
        shell.run("ls", "a.txt\r\nb.txt\r\n", 0, 1_000, 1_250);
        shell.run("false", "", 1, 2_000, 2_000);
        shell.prompt("");
        let blocks = shell.blocks();
        assert_eq!(blocks.len(), 2);

        let ls = &blocks.list[0];
        assert_eq!(shell.row(ls.prompt_line), "~/proj main");
        assert_eq!(shell.row(ls.command_line), "$ ls");
        assert_eq!(ls.command_text(&shell.term), "ls");
        let (first, last) = ls.output_range.unwrap();
        assert_eq!((shell.row(first), shell.row(last)), ("a.txt".to_string(), "b.txt".to_string()));
        assert_eq!((ls.exit, ls.started, ls.ended, ls.running), (Some(0), Some(1_000), Some(1_250), false));
        assert_eq!(ls.duration(), Some(Duration::from_millis(250)));
        assert_eq!(ls.cwd.as_deref(), Some("/Users/me/my proj"));
        assert_eq!(ls.output_text(&shell.term).as_deref(), Some("a.txt\nb.txt"));

        // A command that printed nothing has no output, and a failure says so.
        let failed = &blocks.list[1];
        assert_eq!(failed.command_text(&shell.term), "false");
        assert_eq!((failed.output_range, failed.exit, failed.failed()), (None, Some(1), true));
        assert_eq!(failed.output_text(&shell.term), None);
        // The prompt that waits is not a block, and is the last place to stop at.
        assert!(blocks.next_prompt(failed.prompt_line).is_some());
    }

    #[test]
    fn a_command_that_never_said_it_was_done_ends_where_the_next_prompt_begins_and_the_last_one_runs() {
        let mut shell = Shell::new(40, 30, 100);
        // Started, and the shell went away: no `D`.
        shell.prompt("sleep 5");
        shell.at(1_000);
        shell.feed("\x1b]133;C\x07zzz\r\n");
        shell.run("echo hi", "hi\r\n", 0, 2_000, 2_010);
        shell.prompt("sleep 100");
        shell.at(3_000);
        shell.feed("\x1b]133;C\x07");
        let blocks = shell.blocks();
        assert_eq!(blocks.len(), 3);
        let (killed, done, running) = (&blocks.list[0], &blocks.list[1], &blocks.list[2]);
        assert_eq!((killed.exit, killed.ended, killed.running), (None, None, false));
        assert_eq!(killed.output_text(&shell.term).as_deref(), Some("zzz"));
        assert!(killed.end_line() < done.prompt_line);
        assert_eq!((done.exit, done.running), (Some(0), false));
        assert_eq!((running.exit, running.ended, running.running), (None, None, true));
        assert_eq!(running.output_range, None);
        assert_eq!(running.duration(), None);
        assert_eq!(blocks.last_with_output().map(|block| block.command_line), Some(done.command_line));
    }

    #[test]
    fn what_a_running_command_has_printed_so_far_is_its_output() {
        let mut shell = Shell::new(40, 30, 100);
        shell.prompt("make");
        shell.at(1);
        shell.feed("\x1b]133;C\x07step 1\r\nstep 2\r\n");
        let blocks = shell.blocks();
        let running = &blocks.list[0];
        assert!(running.running);
        assert_eq!(running.output_text(&shell.term).as_deref(), Some("step 1\nstep 2"));
        assert_eq!(blocks.block_at(running.end_line()).map(|block| block.command_line), Some(running.command_line));
    }

    #[test]
    fn an_interrupted_command_has_the_status_the_shell_gave_it_and_one_that_gave_none_has_none() {
        let mut shell = Shell::new(40, 30, 100);
        shell.run("sleep 100", "", 130, 10, 9_000);
        shell.prompt("tail -f log");
        shell.feed("\x1b]133;C\x07line\r\n\x1b]133;D\x07");
        shell.prompt("");
        let blocks = shell.blocks();
        assert_eq!(blocks.len(), 2);
        assert_eq!((blocks.list[0].exit, blocks.list[0].failed()), (Some(130), true));
        // `D` with no code: it ended, and nobody knows how well.
        assert_eq!((blocks.list[1].exit, blocks.list[1].ended.is_some(), blocks.list[1].failed()), (None, true, false));
    }

    #[test]
    fn what_is_said_twice_is_taken_once() {
        let mut shell = Shell::new(40, 30, 100);
        shell.prompt("ls");
        shell.at(100);
        shell.feed("\x1b]133;C\x07\x1b]133;C\x07out\r\n");
        shell.at(200);
        shell.feed("\x1b]133;D;3\x07");
        shell.at(300);
        shell.feed("\x1b]133;D;0\x07");
        shell.prompt("");
        let blocks = shell.blocks();
        assert_eq!(blocks.len(), 1);
        assert_eq!((blocks.list[0].started, blocks.list[0].ended, blocks.list[0].exit), (Some(100), Some(200), Some(3)));
    }

    #[test]
    fn a_shell_that_says_its_marks_twice_makes_one_block_for_each_command() {
        // The person's own integration and Cursio's, for every prompt and command: the first to speak is heard, and a
        // prompt is one mark whoever says it.
        let mut shell = Shell::new(40, 30, 100);
        for (command, from, to) in [("ls", 10, 20), ("pwd", 30, 40)] {
            shell.feed("\x1b]133;A\x07\x1b]133;A;cursio\x07~/proj main\r\n$ \x1b]133;B;cursio\x07\x1b]133;B\x07");
            shell.feed(&format!("{command}\r\n"));
            shell.at(from);
            shell.feed("\x1b]133;C\x07\x1b]133;C;cursio\x07out\r\n");
            shell.at(to);
            shell.feed("\x1b]133;D;0\x07\x1b]133;D;0;cursio\x07");
        }
        shell.feed("\x1b]133;A\x07\x1b]133;A;cursio\x07$ \x1b]133;B\x07\x1b]133;B;cursio\x07");
        let blocks = shell.blocks();
        assert_eq!(blocks.len(), 2);
        let commands: Vec<String> = blocks.iter().map(|block| block.command_text(&shell.term)).collect();
        assert_eq!(commands, ["ls", "pwd"]);
        assert!(blocks.iter().all(|block| block.exit == Some(0) && block.output_range.is_some()));
        assert_eq!(blocks.list[1].ended, Some(40));

        // Cursio's own, heard first, and the other's left out: a different clock for the second would show.
        let mut shell = Shell::new(40, 30, 100);
        shell.feed("\x1b]133;A;cursio\x07$ \x1b]133;B;cursio\x07ls\r\n");
        shell.at(5);
        shell.feed("\x1b]133;C;cursio\x07\x1b]133;C\x07out\r\n");
        shell.at(9);
        shell.feed("\x1b]133;D;0;cursio\x07\x1b]133;D;7\x07");
        let blocks = shell.blocks();
        assert_eq!((blocks.list[0].started, blocks.list[0].ended, blocks.list[0].exit), (Some(5), Some(9), Some(0)));
    }

    #[test]
    fn a_command_that_clears_the_screen_does_not_pass_its_status_to_another() {
        // Only the screen: what was on it is in the history, with its marks.
        let mut shell = Shell::new(40, 6, 100);
        shell.run("false", "bad\r\n", 1, 10, 20);
        shell.run("clear", "\x1b[H\x1b[2J", 0, 30, 40);
        shell.run("ls", "a.txt\r\n", 0, 50, 60);
        shell.prompt("");
        let blocks = shell.blocks();
        let commands: Vec<String> = blocks.iter().map(|block| block.command_text(&shell.term)).collect();
        assert_eq!(commands, ["false", "clear", "ls"]);
        assert_eq!(blocks.iter().map(|block| block.exit).collect::<Vec<_>>(), [Some(1), Some(0), Some(0)]);
        assert_eq!(blocks.list[1].output_range, None);

        // The history too: the marks go with the rows, the status of `clear` has nowhere to go, and nothing that is
        // left says what it did not say.
        let mut shell = Shell::new(40, 6, 100);
        shell.run("false", "bad\r\n", 1, 10, 20);
        shell.run("clear", "\x1b[H\x1b[2J\x1b[3J", 0, 30, 40);
        shell.run("ls", "a.txt\r\n", 0, 50, 60);
        shell.prompt("");
        let blocks = shell.blocks();
        let commands: Vec<String> = blocks.iter().map(|block| block.command_text(&shell.term)).collect();
        assert_eq!(commands, ["ls"]);
        assert_eq!((blocks.list[0].exit, blocks.list[0].started), (Some(0), Some(50)));
    }

    #[test]
    fn the_prompts_of_a_shell_far_away_are_blocks_between_the_start_and_the_end_of_the_ssh_that_ran_it() {
        let mut shell = Shell::new(40, 40, 100);
        shell.prompt("ssh host");
        shell.at(100);
        shell.feed("\x1b]133;C\x07Last login: now\r\n");
        // The far shell says its own marks, in the same stream.
        shell.run("uname", "Linux\r\n", 0, 200, 210);
        shell.run("exit", "logout\r\n", 0, 220, 230);
        // And the near one says its end, which the last of the far ones took: it is not known which was whose.
        shell.at(300);
        shell.feed("Connection closed.\r\n\x1b]133;D;0\x07");
        shell.prompt("");
        let blocks = shell.blocks();
        let commands: Vec<String> = blocks.iter().map(|block| block.command_text(&shell.term)).collect();
        assert_eq!(commands, ["ssh host", "uname", "exit"]);
        let ssh = &blocks.list[0];
        assert_eq!(ssh.output_text(&shell.term).as_deref(), Some("Last login: now"));
        assert!(ssh.end_line() < blocks.list[1].prompt_line);
        assert_eq!((ssh.running, ssh.ended), (false, None));
        // Rows are in one block at most, in order.
        for pair in blocks.list.windows(2) {
            assert!(pair[0].end_line() < pair[1].prompt_line);
        }
    }

    #[test]
    fn a_screen_of_its_own_has_no_blocks_and_the_shells_come_back_with_it_gone() {
        let mut shell = Shell::new(40, 12, 100);
        shell.run("ls", "a\r\n", 0, 1, 2);
        shell.prompt("vim x");
        shell.feed("\x1b]133;C\x07");
        assert_eq!(shell.blocks().len(), 2);
        shell.feed("\x1b[?1049h");
        // The editor, and a shell that says its marks inside it (a terminal in the editor).
        shell.feed("text\r\n\x1b]133;A\x07$ \x1b]133;B\x07ls\r\n\x1b]133;C\x07\x1b]133;D;0\x07");
        assert!(shell.blocks().is_empty());
        assert!(ticks(&shell.term, Line(0), Line(11)).is_empty());
        shell.feed("\x1b[?1049l");
        shell.at(9);
        shell.feed("\x1b]133;D;0\x07");
        let blocks = shell.blocks();
        assert_eq!(blocks.len(), 2);
        assert_eq!((blocks.list[1].exit, blocks.list[1].ended), (Some(0), Some(9)));
    }

    #[test]
    fn a_change_of_width_keeps_the_blocks_and_what_they_say() {
        let mut shell = Shell::new(40, 12, 200);
        shell.run("echo long", &format!("{}\r\nend\r\n", "x".repeat(30)), 0, 1, 2);
        shell.run(&"y".repeat(30), "", 127, 3, 4);
        shell.prompt("");
        let before = shell.blocks();
        assert_eq!(before.len(), 2);
        let text = before.list[0].output_text(&shell.term).unwrap();
        assert_eq!(text, format!("{}\nend", "x".repeat(30)));
        for columns in [20, 8, 40, 100] {
            shell.term.resize(Size(columns, 12));
            let blocks = shell.blocks();
            assert_eq!(blocks.len(), 2, "{columns} columns");
            // Wrapped rows are one line of the text, whatever the width.
            assert_eq!(blocks.list[0].output_text(&shell.term).as_deref(), Some(text.as_str()), "{columns} columns");
            assert_eq!(blocks.list[0].command_text(&shell.term), "echo long", "{columns} columns");
            for pair in blocks.list.windows(2) {
                assert!(pair[0].prompt_line <= pair[0].command_line && pair[0].end_line() < pair[1].prompt_line, "{columns} columns");
            }
            assert_eq!(blocks.list[1].exit, Some(127));
        }
    }

    #[test]
    fn a_prompt_drawn_in_a_window_too_narrow_for_its_lines_begins_on_the_row_of_its_first_line() {
        // The shell counts the lines it fed, and a line of eleven letters is two rows in eight columns: the first row of
        // the prompt is not the row above the one the command is on, in this window or in a wider one.
        let mut shell = Shell::new(8, 12, 200);
        shell.run("echo long", "one\r\n", 0, 1, 2);
        shell.run("true", "two\r\n", 0, 3, 4);
        shell.prompt("");
        for columns in [8, 40, 100, 8] {
            shell.term.resize(Size(columns, 12));
            let blocks = shell.blocks();
            assert_eq!(blocks.len(), 2, "{columns} columns");
            assert_eq!(blocks.list[0].output_text(&shell.term).as_deref(), Some("one"), "{columns} columns");
            assert_eq!(blocks.list[1].output_text(&shell.term).as_deref(), Some("two"), "{columns} columns");
            assert!(blocks.list[0].end_line() < blocks.list[1].prompt_line, "{columns} columns");
            assert_eq!(shell.row(blocks.list[1].prompt_line).chars().next(), Some('~'), "{columns} columns");
        }
    }

    #[test]
    fn a_command_that_wrapped_is_not_part_of_its_output_and_is_read_whole() {
        let mut shell = Shell::new(20, 30, 100);
        let long = "x".repeat(30);
        shell.run(&long, "the output\r\n", 0, 1, 2);
        shell.prompt("");
        let blocks = shell.blocks();
        let block = &blocks.list[0];
        assert!(block.command_end > block.command_line);
        assert_eq!(block.command_text(&shell.term), long);
        assert_eq!(block.output_text(&shell.term).as_deref(), Some("the output"));
    }

    #[test]
    fn the_selection_of_a_block_is_the_terminals_own() {
        let mut shell = Shell::new(40, 30, 100);
        shell.run("ls", "a.txt\r\nb.txt\r\n", 0, 1, 2);
        shell.prompt("");
        let blocks = shell.blocks();
        let last = shell.term.last_column();
        shell.term.selection = blocks.list[0].output_selection(last);
        // Whole rows, as three clicks select them: they end with a line feed.
        assert_eq!(shell.term.selection_to_string().as_deref(), Some("a.txt\nb.txt\n"));
        shell.term.selection = Some(blocks.list[0].command_selection(last));
        assert_eq!(shell.term.selection_to_string().as_deref(), Some("ls"));
        // Nothing to select where nothing was printed.
        shell.run("true", "", 0, 3, 4);
        assert!(shell.blocks().list[1].output_selection(last).is_none());
    }

    #[test]
    fn a_block_is_found_from_any_of_its_rows() {
        let mut shell = Shell::new(40, 40, 100);
        shell.run("ls", "a\r\nb\r\n", 0, 1, 2);
        shell.prompt("");
        shell.run("pwd", "/x\r\n", 0, 3, 4);
        shell.prompt("");
        let blocks = shell.blocks();
        let (ls, pwd) = (&blocks.list[0], &blocks.list[1]);
        for line in ls.prompt_line.0..=ls.end_line().0 {
            assert_eq!(blocks.block_at(Line(line)), Some(ls), "{line}");
        }
        assert_eq!(blocks.block_at(Line(ls.prompt_line.0 - 1)), None);
        assert_eq!(blocks.block_at(pwd.output_range.unwrap().0), Some(pwd));
        // The bare Return between them is on no block's rows; below the last there is the prompt that waits.
        assert_eq!(blocks.block_at(Line(pwd.end_line().0 + 3)), None);
        assert_eq!(blocks.starting_at(pwd.prompt_line), Some(pwd));
        assert_eq!(blocks.starting_at(pwd.command_line), None);
    }

    #[test]
    fn a_jump_goes_to_where_the_prompt_began_from_the_top_of_the_view() {
        let mut shell = Shell::new(40, 40, 100);
        shell.run("ls", "a\r\n", 0, 1, 2);
        shell.prompt("");
        shell.run("pwd", "/x\r\n", 0, 3, 4);
        shell.prompt("");
        let blocks = shell.blocks();
        // Three prompts that began, the bare Return among them; the last waits.
        assert_eq!(blocks.prompts.len(), 4);
        let starts = blocks.prompts.clone();
        assert_eq!(blocks.previous_prompt(starts[2]), Some(starts[1]));
        assert_eq!(blocks.previous_prompt(starts[0]), None);
        assert_eq!(blocks.next_prompt(starts[0]), Some(starts[1]));
        assert_eq!(blocks.next_prompt(starts[3]), None);
        assert_eq!(blocks.next_prompt(Line(-5)), Some(starts[0]));
        assert_eq!(Blocks::default().previous_prompt(Line(0)), None);
        assert!(!Blocks::default().has_prompts() && blocks.has_prompts());
    }

    #[test]
    fn what_the_last_command_that_printed_anything_printed_is_found_and_an_empty_return_is_skipped() {
        let mut shell = Shell::new(40, 30, 100);
        shell.run("ls", "a.txt\r\nb.txt\r\n", 0, 1, 2);
        shell.prompt("");
        shell.prompt("");
        let blocks = shell.blocks();
        let (first, last) = blocks.last_with_output().and_then(|block| block.output_range).unwrap();
        assert_eq!((shell.row(first), shell.row(last)), ("a.txt".to_string(), "b.txt".to_string()));

        // A shell that says only where its prompts are, and not when a command started or ended.
        let mut shell = Shell::new(40, 30, 100);
        shell.prompt("ls");
        shell.feed("a.txt\r\nb.txt\r\n");
        shell.prompt("");
        shell.prompt("pwd");
        shell.feed("/home/me\r\n\r\n");
        shell.prompt("");
        let blocks = shell.blocks();
        assert_eq!(blocks.len(), 2);
        let (first, last) = blocks.last_with_output().and_then(|block| block.output_range).unwrap();
        assert_eq!((shell.row(first), shell.row(last)), ("/home/me".to_string(), "/home/me".to_string()));
        assert_eq!((blocks.list[0].exit, blocks.list[0].started), (None, None));

        // Nothing has been run: there is no output, and there is a prompt to go to.
        let mut shell = Shell::new(40, 30, 100);
        shell.prompt("");
        assert!(shell.blocks().last_with_output().is_none());
        assert!(shell.blocks().has_prompts());
    }

    #[test]
    fn blocks_that_scrolled_off_the_end_of_the_history_are_gone_with_their_rows() {
        let mut shell = Shell::new(40, 10, 60);
        for n in 0..500 {
            shell.run(&format!("cmd {n}"), &format!("out {n}\r\n"), n % 3, 1_000 + n as u64, 1_001 + n as u64);
        }
        shell.prompt("");
        let blocks = shell.blocks();
        // Three rows each and the prompt that waits: no more than the rows there are, and the newest are the ones kept.
        assert!(blocks.len() > 10 && blocks.len() <= (60 + 10) / 3 + 1, "{}", blocks.len());
        let last = blocks.list.last().unwrap();
        assert_eq!(last.command_text(&shell.term), "cmd 499");
        let numbers: Vec<usize> =
            blocks.iter().map(|block| block.command_text(&shell.term).trim_start_matches("cmd ").parse().unwrap()).collect();
        assert!(numbers.windows(2).all(|pair| pair[1] == pair[0] + 1), "{numbers:?}");
        for block in blocks.iter() {
            let number: usize = block.command_text(&shell.term).trim_start_matches("cmd ").parse().unwrap();
            assert_eq!(block.exit, Some((number % 3) as i32));
            assert_eq!(block.output_text(&shell.term), Some(format!("out {number}")));
        }
    }

    /// Rows with nothing in them but the shape of a block: four each, the last of them blank, above the row this is told.
    struct Plain(i32);
    impl Rows for Plain {
        fn wraps(&self, _: Line) -> bool {
            false
        }
        fn blank_from(&self, line: Line, _: usize) -> bool {
            line.0 >= self.0 || line.0.rem_euclid(4) == 3
        }
        fn bottom(&self) -> Line {
            Line(self.0 - 1)
        }
        fn top(&self) -> Line {
            Line(-1_000_000)
        }
    }

    fn mark(line: i32) -> Mark {
        let mut mark = Mark::new(Line(line));
        mark.up = 1;
        mark.started = Some(1);
        mark.ended = Some(2);
        mark.exit = Some(0);
        mark
    }

    #[test]
    fn ten_thousand_blocks_are_a_list_of_a_bounded_size_that_is_searched_in_logarithmic_time() {
        // Each block takes four rows: the prompt's two, a row of output, and a blank one.
        let count = 10_000;
        let found: Vec<Mark> = (0..count).map(|n| mark(-(4 * count) + 4 * n + 1)).collect();
        let rows = Plain(0);
        let started = std::time::Instant::now();
        let blocks = Blocks::build(&rows, &found);
        assert_eq!(blocks.len(), count as usize);
        // What a block takes of memory is what it is, not what the history is: a few hundred bytes.
        assert!(std::mem::size_of::<Block>() <= 128, "{}", std::mem::size_of::<Block>());
        let mut steps = 0u64;
        for n in 0..count {
            let first = -(4 * count) + 4 * n;
            // The prompt's first row, its command row, and the row of output; the blank one is no block's.
            for (offset, hit) in [(0, true), (1, true), (2, true), (3, false)] {
                let found = blocks.block_at(Line(first + offset));
                assert_eq!(found.is_some(), hit, "{n} +{offset}");
                if let Some(block) = found {
                    assert_eq!(block.prompt_line, Line(first));
                    steps += 1;
                }
            }
        }
        assert_eq!(steps, 3 * count as u64);
        assert_eq!(blocks.previous_prompt(Line(0)), Some(Line(-4)));
        assert_eq!(blocks.next_prompt(Line(-(4 * count) - 1)), Some(Line(-(4 * count))));
        // 40,000 lookups and the build of all of it, a debug build or a loaded machine included, in a moment.
        assert!(started.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "{:?}", started.elapsed());
        // And a list four times as long, with four times the lookups: sixteen times the work for a list that is walked from its start for each one (the lookups above take seconds that
        // way, these take half a minute), and the time that is allowed is the same.
        let count = 40_000;
        let found: Vec<Mark> = (0..count).map(|n| mark(-(4 * count) + 4 * n + 1)).collect();
        let started = std::time::Instant::now();
        let blocks = Blocks::build(&rows, &found);
        for n in 0..count {
            let first = -(4 * count) + 4 * n;
            for offset in 0..3 {
                assert_eq!(blocks.block_at(Line(first + offset)).map(|block| block.prompt_line), Some(Line(first)), "{n} +{offset}");
            }
            assert!(blocks.block_at(Line(first + 3)).is_none(), "{n} +3");
        }
        assert!(started.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "{:?} for 160,000 lookups in a list of {count}", started.elapsed());
    }

    #[test]
    fn a_row_is_found_in_its_block_by_looking_at_a_few_blocks_and_not_at_each_one_before_it() {
        // Forty thousand blocks of four rows each, and every row asked for. What a search looks at is counted (`looked_at`), and for that many blocks it is the digits of their number in two
        // at the most, where a walk from the first block looks at thousands of them: a count does not wait on the machine, as the time that the test above allows does.
        let count: i32 = 40_000;
        let found: Vec<Mark> = (0..count).map(|n| mark(-(4 * count) + 4 * n + 1)).collect();
        let blocks = Blocks::build(&Plain(0), &found);
        assert_eq!(blocks.len(), count as usize);
        let most = (usize::BITS - blocks.len().leading_zeros() + 1) as usize;
        for row in -(4 * count)..0 {
            let before = looked_at();
            let block = blocks.block_at(Line(row));
            let looked = looked_at() - before;
            assert!((1..=most).contains(&looked), "row {row}: {looked} blocks were looked at, of {count}, where {most} are the most that a search which halves them looks at");
            assert_eq!(block.is_some(), row.rem_euclid(4) != 3, "row {row}");
        }
    }

    #[test]
    fn marks_that_say_odd_things_make_no_blocks_that_overlap() {
        // A prompt that claims to be longer than the rows between it and the one before it (a reflow does it).
        let mut a = mark(3);
        a.up = 1;
        let mut b = mark(5);
        b.up = 9;
        let blocks = Blocks::build(&Plain(10), &[a, b]);
        assert_eq!(blocks.len(), 2);
        assert!(blocks.list[0].end_line() < blocks.list[1].prompt_line);
        assert!(blocks.list[1].prompt_line <= blocks.list[1].command_line);
        assert!(Blocks::build(&Plain(0), &[]).is_empty());
    }

    #[test]
    fn ticks_are_the_blocks_that_begin_in_view_and_how_they_ended() {
        let mut shell = Shell::new(40, 30, 100);
        shell.run("ls", "a\r\n", 0, 1, 2);
        shell.run("false", "", 1, 3, 4);
        shell.prompt("");
        shell.prompt("sleep 9");
        shell.feed("\x1b]133;C\x07");
        let found = ticks(&shell.term, Line(0), Line(29));
        let statuses: Vec<Status> = found.iter().map(|tick| tick.status).collect();
        assert_eq!(statuses, [Status::Done, Status::Failed, Status::Running]);
        assert_eq!(found[0].line, shell.blocks().list[0].prompt_line);
        assert_eq!((found[0].exit, found[0].duration), (Some(0), Some(Duration::from_millis(1))));
        assert_eq!((found[1].exit, found[2].exit, found[2].duration), (Some(1), None, None));
        // Only the rows asked for.
        let second = found[1].line;
        assert_eq!(ticks(&shell.term, second, second).len(), 1);
        assert!(ticks(&shell.term, Line(second.0 + 1), Line(second.0 + 1)).is_empty());
        // A command that is no longer the last is not running whatever it said.
        shell.run("echo", "x\r\n", 0, 5, 6);
        shell.prompt("");
        assert!(ticks(&shell.term, Line(0), Line(29)).iter().all(|tick| tick.status != Status::Running));
    }

    #[test]
    fn failed_block_packages_last_fifty_lines_and_ticks_detect_json_and_stacktrace_lenses() {
        let mut shell = Shell::new(80, 120, 200);
        shell.feed("\x1b]7;file://localhost/Users/dev/app\x07");
        let mut out = String::new();
        for i in 1..=60 {
            out.push_str(&format!("err line {i}\r\n"));
        }
        shell.run("cargo build", &out, 101, 10, 20);
        shell.run("curl -s api", "{\"ok\":true,\"items\":[1,2]}\r\n", 0, 30, 40);
        shell.run(
            "RUST_BACKTRACE=1 ./app",
            "thread 'main' panicked at src/main.rs:9:5:\r\nboom\r\nstack backtrace:\r\n   0: rust_begin_unwind\r\n   1: app::main\r\n",
            101,
            50,
            60,
        );
        shell.prompt("");

        let blocks = shell.blocks();
        assert_eq!(blocks.len(), 3);
        let packaged = blocks.list[0].package_error(&shell.term, None).unwrap();
        assert!(packaged.contains("`cargo build`"));
        assert!(packaged.contains("Exit code: 101"));
        assert!(packaged.contains("`/Users/dev/app`"));
        assert!(!packaged.contains("err line 10\n"));
        assert!(packaged.contains("err line 11\n"));
        assert!(packaged.contains("err line 60"));

        assert_eq!(blocks.list[1].lens(&shell.term), Some(OutputLens::Json));
        assert_eq!(blocks.list[2].lens(&shell.term), Some(OutputLens::Stacktrace));

        let found = ticks(&shell.term, Line(-200), Line(119));
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].status, Status::Failed);
        assert_eq!(found[1].lens, Some(OutputLens::Json));
        assert_eq!(found[2].lens, Some(OutputLens::Stacktrace));
    }

    #[test]
    fn transient_prompts_collapse_historical_multiline_prompts_and_leave_active_prompt_intact() {
        let mut shell = Shell::new(80, 40, 200);
        // Simulate a 3-line Starship/Powerlevel10k prompt followed by two executed commands and a trailing active prompt.
        shell.feed("\x1b]7;file://localhost/tmp/cursio-transient-proj\x07");
        shell.taps.now = Some(10_000);
        shell.feed("\x1b]133;A\x07\r\n~/cursio-transient-proj on \u{e0a0} feat/transient [!] via \u{e7a8} v1.85.0\r\n\u{276f} \x1b]133;B\x07cargo test --release\r\n");
        shell.feed("\x1b]133;C\x07test result: ok. 12 passed\r\n");
        shell.taps.now = Some(12_500);
        shell.feed("\x1b]133;D;0\x07");

        shell.taps.now = Some(20_000);
        shell.feed("\x1b]133;A\x07\r\n~/cursio-transient-proj on \u{e0a0} feat/transient [!]\r\n\u{276f} \x1b]133;B\x07false\r\n");
        shell.feed("\x1b]133;C\x07");
        shell.taps.now = Some(20_300);
        shell.feed("\x1b]133;D;1\x07");

        // Active 3-line prompt waiting for user input at the bottom.
        shell.feed("\x1b]133;A\x07\r\n~/cursio-transient-proj on \u{e0a0} feat/transient [!]\r\n\u{276f} \x1b]133;B\x07");

        let blocks = shell.blocks();
        assert_eq!(blocks.len(), 2, "only the two executed commands are blocks; the active prompt is untouched");
        assert_eq!(blocks.prompts.len(), 3, "all three prompts (2 historical + 1 active) are tracked");

        let transients = blocks.transient_prompts(&shell.term, None);
        assert_eq!(transients.len(), 2);

        let first = &transients[0];
        assert!(blocks.list[0].is_multiline_prompt());
        assert_eq!(first.spanned_rows(), 3);
        assert_eq!(first.left, "\u{276f} cargo test --release");
        assert_eq!(first.cwd.as_deref(), Some("/tmp/cursio-transient-proj"));
        assert_eq!(first.branch.as_deref(), Some("feat/transient"));
        assert_eq!(first.duration.as_deref(), Some("2.5s"));
        assert_eq!(first.exit, Some(0));
        assert_eq!(
            first.right,
            "/tmp/cursio-transient-proj \u{b7} feat/transient \u{b7} 2.5s \u{b7} exit 0"
        );

        let second = &transients[1];
        assert_eq!(second.left, "\u{276f} false");
        assert_eq!(second.exit, Some(1));
        assert_eq!(second.status, Status::Failed);
        assert!(second.right.contains("exit 1"), "{}", second.right);

        // Verify `transient_tick_header` produces the exact same header for visible ticks.
        let visible = ticks(&shell.term, Line(0), Line(39));
        assert_eq!(visible.len(), 2);
        let tick_hdr = transient_tick_header(&shell.term, &visible[0], None);
        assert_eq!(tick_hdr, *first);

        // Verify the active prompt rows at the bottom of the terminal remain completely intact in the grid.
        let active_start = blocks.prompts[2];
        assert_eq!(
            shell.row(Line(active_start.0 + 1)),
            "~/cursio-transient-proj on \u{e0a0} feat/transient [!]"
        );
        assert_eq!(shell.row(Line(active_start.0 + 2)), "\u{276f}");
    }

    #[test]
    fn ticks_memoizes_finished_block_lens_and_package_error_escapes_backtick_fences() {
        let mut shell = Shell::new(80, 40, 200);
        shell.taps.now = Some(1_000);
        shell.feed("\x1b]133;A\x07$ \x1b]133;B\x07cat payload.json\r\n");
        shell.feed("\x1b]133;C\x07{\"ok\":true,\"items\":[1,2,3]}\r\n");
        shell.taps.now = Some(1_200);
        shell.feed("\x1b]133;D;0\x07");

        let mark = marks::scan(shell.term.grid(), Line(-200), Line(39)).remove(0);
        let key = LensCacheKey {
            started: Some(1_000),
            ended: Some(1_200),
            exit: Some(0),
            column: 2,
            span_rows: 0,
            edge_hash: hash_row_edges(&shell.term, Line(1), Line(1)),
            command_hash: hash_command_row(&shell.term, &mark),
            // The pane's own height, which is what is kept when nobody said how tall it was as the block ended.
            screen_rows: shell.term.screen_lines(),
        };
        let (hits_before, misses_before) = lens_cache_stats();
        let first = ticks(&shell.term, Line(-200), Line(39));
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].lens, Some(OutputLens::Json));
        let (hits_mid, misses_mid) = lens_cache_stats();
        assert!(misses_mid > misses_before || hits_mid > hits_before);
        assert_eq!(
            LENS_CACHE.lock().unwrap().entries.get(&key).copied(),
            Some(Some(OutputLens::Json))
        );

        let second = ticks(&shell.term, Line(-200), Line(39));
        assert_eq!(second[0].lens, Some(OutputLens::Json));
        let (hits_after, _misses_after) = lens_cache_stats();
        assert!(hits_after > hits_mid, "repeated ticks() must hit memoized lens cache");

        let fenced = package_error_for_agent(
            "echo `uname`",
            1,
            Some("/tmp/dir`with`tick"),
            Some("error snippet:\n```rust\npanic!();\n```\ndone"),
        );
        assert!(fenced.contains("- Command: `` echo `uname` ``\n"), "{fenced}");
        assert!(fenced.contains("- Folder: ``/tmp/dir`with`tick``\n"), "{fenced}");
        assert!(fenced.contains("\n````\nerror snippet:\n```rust\npanic!();\n```\ndone\n````"), "{fenced}");

        // Transient prompt without prompt branch token does not read `.git/HEAD` from disk.
        let tp = format_transient_prompt("cargo check", Some(crate::testkit::tree::root().to_str().expect("the tree is at a path that is text")), Some("~/proj"), None, Some(0));
        assert_eq!(tp.branch, None);
    }

    #[test]
    fn the_names_of_the_controls_of_a_block_are_kept() {
        assert_eq!(Action::AskAgent.label(), "Ask agent");
        assert_eq!(Action::AskAgent.probe_id(), "block-fix-agent");
        assert_eq!(Action::Rerun.label(), "Rerun");
        assert_eq!(Action::Rerun.probe_id(), "block-rerun");
        assert_eq!(Action::Copy.probe_id(), "block-copy");
        assert_eq!(Action::More.probe_id(), "block-more");
        assert_eq!(Action::CopyCommand.label(), "Copy command");
        assert_eq!(Action::CopyOutput.label(), "Copy output");
        assert_eq!(Action::SelectOutput.label(), "Select output");
        assert_eq!(Action::CopyCommand.probe_id(), "block-chip-copy-command");
        assert_eq!(Action::CopyOutput.probe_id(), "block-chip-copy-output");
        assert_eq!(Action::SelectOutput.probe_id(), "block-chip-select-output");
    }

    #[test]
    fn a_block_has_a_control_for_the_next_thing_to_do_and_none_else_until_it_is_pointed_at() {
        use Action::*;
        use Status::*;
        // Every state there is: how it ended, whether the pointer is on it, whether an agent could take it.
        let table: [(Status, bool, bool, &[Action]); 12] = [
            // At rest: the gutter, and for a failed block with an agent the one chip.
            (Done, false, true, &[]),
            (Done, false, false, &[]),
            (Running, false, true, &[]),
            (Running, false, false, &[]),
            (Failed, false, true, &[AskAgent]),
            (Failed, false, false, &[]),
            // Pointed at: Copy, Rerun and the rest behind More; a block that still runs cannot run again.
            (Done, true, true, &[Copy, Rerun, More]),
            (Done, true, false, &[Copy, Rerun, More]),
            (Running, true, true, &[Copy, More]),
            (Running, true, false, &[Copy, More]),
            // A failed one keeps its chip, and gives Copy to the list behind More.
            (Failed, true, true, &[AskAgent, Rerun, More]),
            (Failed, true, false, &[Copy, Rerun, More]),
        ];
        for (status, hovered, has_agent, expected) in table {
            assert_eq!(chips_for(status, hovered, has_agent), expected, "{status:?} hovered {hovered} agent {has_agent}");
        }
    }

    #[test]
    fn no_block_shows_more_than_three_controls_and_at_rest_only_the_chip() {
        for status in [Status::Done, Status::Failed, Status::Running] {
            for hovered in [false, true] {
                for has_agent in [false, true] {
                    let chips = chips_for(status, hovered, has_agent);
                    assert!(chips.len() <= MOST_CONTROLS, "{status:?} hovered {hovered}: {chips:?}");
                    if !hovered {
                        assert!(chips.iter().all(|chip| *chip == Action::AskAgent), "{status:?} at rest: {chips:?}");
                        assert_eq!(chips.is_empty(), !(status == Status::Failed && has_agent));
                    }
                    // Whatever the block can do is in reach: on it, or in the menu behind More.
                    let facts = Facts { status, has_command: true, has_output: true, lens: Some(OutputLens::Json) };
                    let controls = controls_for(facts, hovered, has_agent);
                    assert!(controls.chips.len() <= MOST_CONTROLS);
                    if hovered {
                        let reach = |action: Action| controls.chips.contains(&action) || controls.more.contains(&action);
                        assert!(reach(Action::SelectOutput) && reach(Action::Lens));
                        assert!(reach(Action::CopyOutput) || controls.copy.contains(&Action::CopyOutput));
                        assert_eq!(reach(Action::AskAgent), status == Status::Failed);
                        assert_eq!(reach(Action::Rerun), status != Status::Running);
                    }
                }
            }
        }
    }

    #[test]
    fn a_control_with_nothing_behind_it_is_not_shown() {
        let facts = |status, has_command, has_output, lens| Facts { status, has_command, has_output, lens };
        // A block that printed nothing has no output to copy or select; its command can be copied, and run again.
        let quiet = controls_for(facts(Status::Done, true, false, None), true, true);
        assert_eq!(quiet.chips, vec![Action::Copy, Action::Rerun]);
        assert_eq!(quiet.copy, vec![Action::CopyCommand]);
        assert!(quiet.more.is_empty(), "nothing is behind More: {:?}", quiet.more);
        // One that has neither has nothing to copy, and nothing to run again.
        let bare = controls_for(facts(Status::Done, false, false, None), true, true);
        assert!(bare.chips.is_empty() && bare.copy.is_empty() && bare.more.is_empty(), "{bare:?}");
        // The list behind Copy has the output first.
        let full = controls_for(facts(Status::Done, true, true, Some(OutputLens::Stacktrace)), true, false);
        assert_eq!(full.chips, vec![Action::Copy, Action::Rerun, Action::More]);
        assert_eq!(full.copy, vec![Action::CopyOutput, Action::CopyCommand]);
        assert_eq!(full.more, vec![Action::SelectOutput, Action::Lens]);
        // A failed block that has the chip has Copy and the rest in the list; with no agent the chip is a row of it.
        let failed = controls_for(facts(Status::Failed, true, true, None), true, true);
        assert_eq!(failed.chips, vec![Action::AskAgent, Action::Rerun, Action::More]);
        assert_eq!(failed.more, vec![Action::CopyOutput, Action::CopyCommand, Action::SelectOutput]);
        let alone = controls_for(facts(Status::Failed, true, true, None), true, false);
        assert_eq!(alone.chips, vec![Action::Copy, Action::Rerun, Action::More]);
        assert_eq!(alone.more, vec![Action::AskAgent, Action::SelectOutput]);
        // A block that runs has nothing to run again, and its chip is not there at rest.
        let running = controls_for(facts(Status::Running, true, true, None), true, true);
        assert_eq!(running.chips, vec![Action::Copy, Action::More]);
        assert_eq!(running.more, vec![Action::SelectOutput]);
        assert!(controls_for(facts(Status::Running, true, true, None), false, true).chips.is_empty());
    }

    #[test]
    fn the_mark_in_the_gutter_says_how_the_block_ended_and_how_long_it_took() {
        let secs = |millis| Some(Duration::from_millis(millis));
        assert_eq!(strip_words(Status::Done, Some(0), secs(1_300)), "Done \u{b7} 1.3s");
        assert_eq!(strip_words(Status::Done, None, None), "Done");
        assert_eq!(strip_words(Status::Failed, Some(2), secs(12_000)), "Failed, exit 2 \u{b7} 12s");
        assert_eq!(strip_words(Status::Failed, None, secs(40)), "Failed");
        // A command that is quick is not timed, and one that runs has not taken a time yet.
        assert_eq!(strip_words(Status::Done, Some(0), secs(40)), "Done");
        assert_eq!(strip_words(Status::Running, None, secs(5_000)), "Running");
    }

    #[test]
    fn a_block_is_pointed_at_from_its_prompt_to_the_last_row_of_its_output() {
        let tick = |line, command_end, output: Option<(i32, i32)>| Tick {
            line: Line(line),
            command_line: Line(line),
            command_column: 9,
            command_end: Line(command_end),
            has_command: true,
            status: Status::Done,
            exit: Some(0),
            started: None,
            duration: None,
            output_range: output.map(|(first, last)| (Line(first), Line(last))),
            lens: None,
        };
        assert_eq!(tick(4, 4, None).rows(), (Line(4), Line(4)));
        assert_eq!(tick(4, 5, None).rows(), (Line(4), Line(5)));
        assert_eq!(tick(4, 4, Some((5, 9))).rows(), (Line(4), Line(9)));
        assert!(tick(4, 4, Some((5, 9))).facts().has_output && !tick(4, 4, None).facts().has_output);
    }

    #[test]
    fn rerun_payload_and_diagnostic_for_agent_respect_60_lines_and_4kb_bounds() {
        assert_eq!(rerun_payload("   ", false), None);
        assert_eq!(rerun_payload("cargo test --release", false), Some(b"cargo test --release\r".to_vec()));
        assert_eq!(
            rerun_payload("cargo test", true),
            Some(b"\x1b[200~cargo test\x1b[201~\r".to_vec())
        );
        // Strips embedded ESC / Ctrl-C control characters.
        assert_eq!(
            rerun_payload("echo \x1b[201~hi\x03", true),
            Some(b"\x1b[200~echo [201~hi\x1b[201~\r".to_vec())
        );
        // Multi-line command requires bracketed paste to execute safely.
        assert_eq!(rerun_payload("echo a\necho b", false), None);
        assert_eq!(
            rerun_payload("echo a\necho b", true),
            Some(b"\x1b[200~echo a\recho b\x1b[201~\r".to_vec())
        );

        // Diagnostic payload keeps last 60 lines when under 4 KB.
        let mut lines_80 = String::new();
        for i in 1..=80 {
            lines_80.push_str(&format!("line {i}\n"));
        }
        let diag = format_diagnostic_for_agent("cargo test", 101, Some("/Users/dev/proj"), Some(&lines_80));
        assert!(diag.contains("- Command: `cargo test`\n"));
        assert!(diag.contains("- Folder: `/Users/dev/proj`\n"));
        assert!(diag.contains("- Exit code: 101\n"));
        assert!(!diag.contains("\nline 20\n"));
        assert!(diag.contains("\nline 21\n"));
        assert!(diag.contains("\nline 80\n"));

        // Diagnostic payload caps output snippet at 4 KB (4096 bytes) on a valid UTF-8 boundary.
        let huge_line = "\u{00e9}".repeat(3000); // 6000 bytes of 2-byte UTF-8 chars
        let capped = tail_lines_and_bytes(&huge_line, DIAGNOSTIC_TAIL_LINES, DIAGNOSTIC_MAX_BYTES);
        assert!(capped.len() <= DIAGNOSTIC_MAX_BYTES);
        assert_eq!(capped.len(), DIAGNOSTIC_MAX_BYTES);
    }
}
