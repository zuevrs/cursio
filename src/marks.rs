//! Where the prompts are, for a shell that says so, and what it said of the command typed at each.
//!
//! A shell with integration marks where its prompt began with `ESC ] 133 ; A` and where it ends with `ESC ] 133 ; B` (see
//! `osc::Taps`). The emulator underneath ignores both, and has no place to keep a position that goes on pointing at the
//! same text when the text scrolls out of sight, is cut off the end of the history, is reflowed to another width, or is
//! sent again to a window that has just come. So the mark is put into the text itself: the first cell of the row a prompt
//! ends on carries a hyperlink of a made-up kind (`cursio-mark:prompt`, which `links` does not open), whose id says how many
//! rows above that the prompt began, and, as the shell goes on to say it, when the command typed there started (`C`) and
//! how and when it ended (`D`), and the folder it was typed in. A cell goes where its text goes, and the server's picture
//! of the screen, which is what a window is sent, replays it as the hyperlink it is.
//!
//! The id is a list: `up1,c2,s1700000000000,e1700000000250,x0,w/Users/me,n8123456789`, where a part is a letter and its
//! value, in the order those are said, and a folder is in percent-encoding so that no part holds a comma, a colon or a
//! semicolon, which a hyperlink's id may not. `n` is the name that the scanner counted for the run (`Mark::serial`), said
//! last and left out of an id that it would make too long; a reader that does not know a letter leaves its part out.
//!
//! What it does not survive: a program drawing over that cell (a prompt that is redrawn says where it is again, but a row
//! that was erased is no longer a prompt), and the rows of a screen that was cleared.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions as _, Grid, Scroll};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell, Flags, Hyperlink};
use alacritty_terminal::term::{Term, TermMode};
use std::fmt::Write as _;

/// What the mark is, as a link. It is not one `links::allowed` would open.
const URI: &str = "cursio-mark:prompt";

/// A folder longer than this is not kept: it is in every mark, and every mark is in the picture of the screen.
const CWD_LONGEST: usize = 400;

/// A mark's id is longer than this only when a program wrote it: with every number at its largest and a folder of `CWD_LONGEST` bytes
/// that is all percent-encoding it is about 1,300 bytes. A link of the mark's kind with a longer id is not read as a mark, for it is
/// read again on each row of every frame, and a program can make it as long as a screen's worth of bytes.
const ID_LONGEST: usize = 2048;

/// A prompt that the shell said it drew, and what it said of the command typed at it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    /// The row the prompt ends on, where the command is typed.
    pub line: Line,
    /// How many lines above that it began (a prompt of two lines: one): the lines the shell fed, which is the rows only
    /// until the text is reflowed to another width (see `cmdblocks`, which finds the row).
    pub up: u16,
    /// The column it ended at, which is where the command begins on its row.
    pub column: u16,
    /// When the command's output began, and when it ended, in milliseconds since the epoch by the clock of whoever heard
    /// it, and the status it ended with. Each is there when the shell said it.
    pub started: Option<u64>,
    pub ended: Option<u64>,
    pub exit: Option<i32>,
    /// The folder the shell was in.
    pub cwd: Option<String>,
    /// The name that the scanner counted for this run when it heard the command begin: the server's (`osc::Taps::naming`), or a window's, which goes on from the name that ends the picture it was sent
    /// (`osc::Taps::seed`). It is a count that the two keep apart and that can be out of step, so it is for telling two runs apart and never for finding one (`terminal::excerpt::block_of`). None where nobody named it.
    pub serial: Option<u64>,
}

impl Mark {
    /// A mark on this row, that says nothing yet.
    pub fn new(line: Line) -> Mark {
        Mark { line, up: 0, column: 0, started: None, ended: None, exit: None, cwd: None, serial: None }
    }

    /// Whether the prompt spanned more than one line (`OSC 133;A` was one or more line feeds above `OSC 133;B`).
    pub fn is_multiline(&self) -> bool {
        self.up > 0
    }

    /// Whether a command was executed at this prompt (`OSC 133;C` or `OSC 133;D` was recorded).
    pub fn is_executed(&self) -> bool {
        self.started.is_some() || self.ended.is_some()
    }

    /// Whether the command at this prompt has finished (`OSC 133;D` was recorded).
    pub fn is_finished(&self) -> bool {
        self.ended.is_some()
    }

    /// Elapsed duration of the command (`ended - started`), when both timestamps are present.
    pub fn duration(&self) -> Option<std::time::Duration> {
        self.ended.zip(self.started).and_then(|(e, s)| e.checked_sub(s)).map(std::time::Duration::from_millis)
    }

    /// Unreflowed prompt row span `(prompt_start_line, prompt_end_line)` based on `self.up`.
    pub fn unreflowed_prompt_range(&self) -> (Line, Line) {
        (Line(self.line.0 - i32::from(self.up)), self.line)
    }

    /// What the cell says, as the hyperlink's id.
    fn id(&self) -> String {
        let mut id = format!("up{}", self.up);
        if self.column > 0 {
            let _ = write!(id, ",c{}", self.column);
        }
        if let Some(at) = self.started {
            let _ = write!(id, ",s{at}");
        }
        if let Some(at) = self.ended {
            let _ = write!(id, ",e{at}");
        }
        if let Some(code) = self.exit {
            let _ = write!(id, ",x{code}");
        }
        if let Some(cwd) = &self.cwd {
            let _ = write!(id, ",w{}", encode(cwd));
        }
        // The name goes last and is left out where it would make the id too long to be a mark (`ID_LONGEST`): a run is never lost for the name that it was given, and is then found as one that has none.
        if let Some(serial) = self.serial {
            let part = format!(",n{serial}");
            if id.len() + part.len() <= ID_LONGEST {
                id.push_str(&part);
            }
        }
        id
    }

    /// What an id says. A part that is not understood is left out, so that a newer window or server can say more.
    fn parse(line: Line, id: &str) -> Mark {
        let mut mark = Mark::new(line);
        for part in id.split(',') {
            if let Some(up) = part.strip_prefix("up") {
                mark.up = up.parse().unwrap_or(0);
                continue;
            }
            let Some((key, value)) = part.split_at_checked(1) else { continue };
            match key {
                "c" => mark.column = value.parse().unwrap_or(0),
                "s" => mark.started = value.parse().ok(),
                "n" => mark.serial = value.parse().ok(),
                "e" => mark.ended = value.parse().ok(),
                "x" => mark.exit = value.parse().ok(),
                "w" => mark.cwd = Some(decode(value.as_bytes())),
                _ => {}
            }
        }
        mark
    }
}

/// The time, as marks are stamped with it: milliseconds since the epoch.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}

/// A folder as it goes in an id: what is plain stays, the rest is `%` and two hexadecimal digits.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"/._~@+-".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// What `encode` made, and what a shell says in `OSC 7` (the same encoding): text, with what is not valid left as it is.
pub fn decode(text: &[u8]) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let hex = |digit: u8| char::from(digit).to_digit(16);
        if text[at] == b'%'
            && let (Some(high), Some(low)) = (text.get(at + 1).and_then(|&d| hex(d)), text.get(at + 2).and_then(|&d| hex(d)))
        {
            bytes.push((high * 16 + low) as u8);
            at += 3;
        } else {
            bytes.push(text[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Whether a folder is written from the root of a drive (`C:\...`) or of a computer (`\\server\share`): a folder that is not is another place at
/// every prompt, and one program is in a folder when another is in a different one.
pub fn is_a_whole_place(folder: &str) -> bool {
    let bytes = folder.as_bytes();
    let on_a_drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/');
    on_a_drive || (folder.starts_with(r"\\") && folder.len() > 2)
}

/// The folder that a Windows shell says it is in with `OSC 9 ; 9 ; folder` (ConEmu's way, which Windows Terminal reads and a `PROMPT` of `cmd` and a
/// `prompt` function of PowerShell can write), with `\` for `/` and without the quotes that it may be written in: None when it is not a whole place
/// (`is_a_whole_place`) or has a control character or a quote left in it.
pub fn windows_folder(text: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(text).ok()?;
    let text = text.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).unwrap_or(text);
    if text.chars().any(|letter| letter.is_control() || letter == '"') {
        return None;
    }
    let folder = text.replace('/', "\\");
    is_a_whole_place(&folder).then_some(folder)
}

/// The folder that the path of a `file:` address names on Windows, where the drive is the first part of the path (`/C:/Users/me`: what a shell
/// says in `OSC 7` and a program in a link): `C:\Users\me`. A path that an agent writes with the backslashes of Windows behind the `file:///` that it put in front (`/C:\Users\me`, or
/// `/C:%5CUsers%5Cme` once the escapes are read) is the same folder. None for a path that does not begin with a drive, which a program reads as it is.
pub fn drive_folder(path: &str) -> Option<String> {
    let rest = path.strip_prefix('/')?;
    let bytes = rest.as_bytes();
    if bytes.len() < 2 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' || bytes.get(2).is_some_and(|&byte| !matches!(byte, b'/' | b'\\')) {
        return None;
    }
    let mut folder = rest.replace('/', "\\");
    if folder.len() == 2 {
        folder.push('\\');
    }
    Some(folder)
}

/// The folder on a drive of Windows that a shell of Unix on that Windows says it is in (`OSC 7`): `/c/Users/me` in Git Bash (MSYS has the drives under the root) and
/// `/mnt/c/Users/me` in WSL (where a distribution has them by default), which are `C:\Users\me`. A path with one name only (`/c`, `/a`) is as it says, since it is as
/// likely a folder of that name as a drive, and a `/mnt/c` is a drive for sure; a path that has an empty name (`//`), a `\` or a control character in it, or whose first
/// name is not one letter, is none of these and stays as the shell said it (`/home/me`, `/tmp`: WSL's own files, which no folder of Windows is).
pub fn unix_drive_folder(path: &str) -> Option<String> {
    let (rest, by_mount) = match path.strip_prefix("/mnt/") {
        Some(rest) => (rest, true),
        None => (path.strip_prefix('/')?, false),
    };
    let (drive, below) = match rest.split_once('/') {
        Some((drive, below)) => (drive, Some(below)),
        None => (rest, None),
    };
    let mut letters = drive.chars();
    let letter = letters.next().filter(|letter| letter.is_ascii_alphabetic()).filter(|_| letters.next().is_none())?;
    let below = match below {
        // `/mnt/c` and `/mnt/c/` are the drive; `/c` alone is as likely a folder named `c`, and `/c/` is not asked for.
        None | Some("") if by_mount => "",
        Some(below) if !below.is_empty() => below.strip_suffix('/').unwrap_or(below),
        _ => return None,
    };
    if below.split('/').any(|name| name.is_empty() && !below.is_empty()) || below.chars().any(|letter| letter == '\\' || letter.is_control()) {
        return None;
    }
    Some(format!("{}:\\{}", letter.to_ascii_uppercase(), below.replace('/', "\\")))
}

fn write(grid: &mut Grid<Cell>, mark: &Mark) {
    grid[mark.line][Column(0)].set_hyperlink(Some(Hyperlink::new(Some(mark.id()), URI.to_string())));
}

/// Marks the row the cursor is on as the end of a prompt that began `up` rows above, in the folder `cwd` when the shell
/// said which. A program that has a screen of its own (the alternate one) has no prompt.
pub fn tag<T: EventListener>(term: &mut Term<T>, up: u16, cwd: Option<&str>) {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return;
    }
    let grid = term.grid_mut();
    let mut mark = Mark::new(grid.cursor.point.line);
    mark.up = up;
    mark.column = u16::try_from(grid.cursor.point.column.0).unwrap_or(u16::MAX);
    mark.cwd = cwd.filter(|cwd| cwd.len() <= CWD_LONGEST).map(str::to_string);
    write(grid, &mark);
}

/// The last prompt at or above the cursor, which is the one whose command is being run or has just been.
fn last_mark(grid: &Grid<Cell>) -> Option<Mark> {
    let top = grid.topmost_line().0;
    (top..=grid.cursor.point.line.0).rev().find_map(|line| link(grid, Line(line)))
}

fn link(grid: &Grid<Cell>, line: Line) -> Option<Mark> {
    let link = grid[line][Column(0)].hyperlink()?;
    is_mark(&link).then(|| Mark::parse(line, link.id()))
}

/// Whether a link on the first cell of a row is a mark and not something a program drew in its likeness.
fn is_mark(link: &Hyperlink) -> bool {
    link.uri() == URI && link.id().len() <= ID_LONGEST
}

/// The shell said the command typed at the last prompt is run, at `now`. Said again, or said with no prompt that it could
/// be of, it changes nothing; a command that was run is not started again.
pub fn command_started<T: EventListener>(term: &mut Term<T>, now: u64) -> bool {
    command_started_as(term, now, None)
}

/// `command_started` for a run that the scanner named (`Mark::serial`): the name is written into the mark with the moment, and stays in it when the end of the command is written.
pub fn command_started_as<T: EventListener>(term: &mut Term<T>, now: u64, serial: Option<u64>) -> bool {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return false;
    }
    let grid = term.grid_mut();
    let Some(mut mark) = last_mark(grid) else { return false };
    if mark.started.is_some() || mark.ended.is_some() {
        return false;
    }
    mark.started = Some(now);
    mark.serial = serial;
    write(grid, &mark);
    true
}

/// The shell said the command is done, at `now`, with this status when it said one. The mark that says it, when there is
/// one of a command that has not ended (a prompt that scrolled off the history has none, and what is left must not be
/// given its status).
pub fn command_ended<T: EventListener>(term: &mut Term<T>, exit: Option<i32>, now: u64) -> Option<Mark> {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return None;
    }
    let grid = term.grid_mut();
    let mut mark = last_mark(grid).filter(|mark| mark.ended.is_none())?;
    mark.ended = Some(now);
    mark.exit = exit;
    write(grid, &mark);
    Some(mark)
}

/// The prompts there are on these rows, the oldest first.
pub fn scan(grid: &Grid<Cell>, from: Line, to: Line) -> Vec<Mark> {
    (from.0.max(grid.topmost_line().0)..=to.0.min(grid.bottommost_line().0)).filter_map(|line| link(grid, Line(line))).collect()
}

/// Whether there is a prompt on any of these rows. It stops at the first and reads no mark: a question about the rows below the screen
/// is asked in every frame, and `scan` would read all of them for one answer of yes or no.
pub fn any(grid: &Grid<Cell>, from: Line, to: Line) -> bool {
    (from.0.max(grid.topmost_line().0)..=to.0.min(grid.bottommost_line().0))
        .any(|line| grid[Line(line)][Column(0)].hyperlink().is_some_and(|link| is_mark(&link)))
}

/// The prompts there are in the history and on the screen, the oldest first. A scan of the rows, which a key press can
/// afford and a frame cannot.
pub fn marks<T: EventListener>(term: &Term<T>) -> Vec<Mark> {
    let grid = term.grid();
    scan(grid, grid.topmost_line(), grid.bottommost_line())
}

/// The mark of a row and the cell that it is on: the first cell where there is one, else the first of the others that holds one.
fn placed(grid: &Grid<Cell>, line: Line, columns: usize) -> Option<(usize, Mark)> {
    let row = &grid[line];
    let at = |column: usize| -> Option<Mark> {
        let cell = &row[Column(column)];
        cell.extra.as_ref()?;
        let link = cell.hyperlink()?;
        is_mark(&link).then(|| Mark::parse(line, link.id()))
    };
    if let Some(mark) = at(0) {
        return Some((0, mark));
    }
    (1..columns).find_map(|column| at(column).map(|mark| (column, mark)))
}

/// Puts the marks back where their prompts are after the rows were wrapped again at another width. A mark is the link on the first cell of the row a prompt ended on, and its `column` says where
/// on that row the command begins. The emulator takes the cells with their text: a row that is joined to the one above it carries its first cell into the middle of the longer row, where
/// `scan` does not look, and a row that is cut puts the place where the command began past its end, on a row below. Each mark is found wherever on its row it is and written again on the
/// first cell of the row where its command begins now, counted from there; one that is where it belongs is left alone. A first cell that holds a link of a program's own has no room for a mark,
/// and neither has a row that does not run into the ones below it as far as the command went: those stay as they are.
pub fn settle<T: EventListener>(term: &mut Term<T>) {
    // The screen of a program that has one of its own is not the one that holds the prompts, and the one behind it cannot be reached without clearing the one in front.
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return;
    }
    let grid = term.grid_mut();
    let columns = grid.columns();
    let (top, bottom) = (grid.topmost_line(), grid.bottommost_line());
    for number in top.0..=bottom.0 {
        let line = Line(number);
        let Some((at, mut mark)) = placed(grid, line, columns) else { continue };
        let (mut row, mut column) = (line, at + usize::from(mark.column));
        while column >= columns && row < bottom && grid[row][grid.last_column()].flags.contains(Flags::WRAPLINE) {
            column -= columns;
            row = Line(row.0 + 1);
        }
        if column >= columns || (row == line && at == 0) || grid[row][Column(0)].hyperlink().is_some() {
            continue;
        }
        grid[line][Column(at)].set_hyperlink(None);
        mark.line = row;
        mark.column = u16::try_from(column).unwrap_or(u16::MAX);
        write(grid, &mark);
    }
}

/// The terminal was given another size, and had `was` columns: where the width is not the same the rows were wrapped again, and the marks are put where their prompts are (`settle`).
pub fn resized<T: EventListener>(term: &mut Term<T>, was: usize) {
    if term.columns() != was {
        settle(term);
    }
}

/// Scrolls the view so that this row is at its top, as far as the history goes, and says whether that moved it.
pub fn show_at_top<T: EventListener>(term: &mut Term<T>, line: Line) -> bool {
    let wanted = (-line.0).clamp(0, term.grid().history_size() as i32);
    let now = term.grid().display_offset() as i32;
    if wanted == now {
        return false;
    }
    term.scroll_display(Scroll::Delta(wanted - now));
    true
}

/// A prompt's line range and execution metadata, used by transient prompt collapsing to distinguish
/// historical multi-line prompts from the active (unexecuted) prompt at the bottom of the terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptRange {
    /// Unreflowed first row of the prompt (`mark.line - mark.up`).
    pub start_line: Line,
    /// Row where the prompt ended (`OSC 133;B`) and the command began.
    pub end_line: Line,
    /// Column where the prompt ended and the command began.
    pub command_column: u16,
    /// Number of line feeds between `OSC 133;A` and `OSC 133;B`.
    pub up: u16,
    /// Whether this prompt is a historical prompt (a command was started/finished at it, or a subsequent prompt exists).
    pub historical: bool,
    /// Whether this prompt is the active prompt waiting for user input.
    pub active: bool,
    /// Working directory recorded at the prompt (`OSC 7`).
    pub cwd: Option<String>,
    /// Exit status of the command (`OSC 133;D`), if finished.
    pub exit: Option<i32>,
    /// Duration of the command (`ended - started`), if finished.
    pub duration: Option<std::time::Duration>,
}

impl PromptRange {
    /// Whether this prompt is eligible to be collapsed into a single-line transient header:
    /// it is a historical prompt (not the active prompt waiting for input).
    pub fn is_collapsible(&self) -> bool {
        self.historical && !self.active
    }
}

/// Computes the `PromptRange`s for all marked prompts in `term`, oldest first.
/// The last prompt is marked `active = true` when no command has started or ended at it.
pub fn prompt_ranges<T: EventListener>(term: &Term<T>) -> Vec<PromptRange> {
    let found = marks(term);
    let len = found.len();
    found
        .into_iter()
        .enumerate()
        .map(|(idx, mark)| {
            let is_last = idx + 1 == len;
            let executed = mark.is_executed();
            let active = is_last && !executed;
            let historical = executed || !is_last;
            let (start_line, end_line) = mark.unreflowed_prompt_range();
            let duration = mark.duration();
            PromptRange {
                start_line,
                end_line,
                command_column: mark.column,
                up: mark.up,
                historical,
                active,
                cwd: mark.cwd,
                exit: mark.exit,
                duration,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osc::{self, Taps};
    use crate::snapshot;
    use alacritty_terminal::grid::Dimensions;
    use alacritty_terminal::term::Osc52;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    use crate::testkit::term::Size;

    struct Quiet;
    impl EventListener for Quiet {}

    /// A terminal as the window has it, and what feeds it.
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

        /// What a shell with integration prints for a prompt of two lines, and the command typed at it: the end of the
        /// prompt is said after its last character, where the person starts to type.
        fn prompt(&mut self, command: &str) {
            self.feed(&format!("\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07{command}\r\n"));
        }

        fn row(&self, line: Line) -> String {
            let grid = self.term.grid();
            (0..grid.columns()).map(|column| grid[line][Column(column)].c).collect::<String>().trim_end().to_string()
        }
    }

    /// A session: `ls` with two lines of output, an empty Return, `pwd`, and the prompt that waits.
    fn session(shell: &mut Shell) {
        shell.prompt("ls");
        shell.feed("a.txt\r\nb.txt\r\n");
        shell.prompt("");
        shell.prompt("pwd");
        shell.feed("/home/me\r\n\r\n");
        shell.prompt("");
    }

    #[test]
    fn a_prompt_is_marked_where_it_ends_and_says_how_far_up_it_began() {
        let mut shell = Shell::new(40, 20, 100);
        session(&mut shell);
        let found = marks(&shell.term);
        assert_eq!(found.len(), 4);
        assert!(found.iter().all(|mark| mark.up == 1));
        // Each is on the row where the command was typed, and the prompt began on the row above.
        for mark in &found {
            assert!(shell.row(mark.line).starts_with('$'), "{:?}", shell.row(mark.line));
            assert_eq!(shell.row(Line(mark.line.0 - i32::from(mark.up))), "~/proj main");
        }
        // Not drawn any different: it is a link that nothing opens.
        #[cfg(feature = "gui")]
        assert!(
            crate::links::link_at(&shell.term, alacritty_terminal::index::Point::new(found[0].line, Column(0))).is_none()
        );
    }

    #[test]
    fn the_marks_follow_the_text_out_of_the_screen_and_off_the_end_of_the_history() {
        let mut shell = Shell::new(40, 6, 30);
        for n in 0..40 {
            shell.prompt(&format!("cmd {n}"));
            shell.feed(&format!("out {n}\r\n"));
        }
        let found = marks(&shell.term);
        // There are more than a screen of them, and fewer than were made: the oldest went with their rows.
        assert!(found.len() > 6 && found.len() < 40, "{}", found.len());
        let numbers: Vec<usize> =
            found.iter().map(|mark| shell.row(mark.line).trim_start_matches("$ cmd ").parse().unwrap()).collect();
        assert!(numbers.windows(2).all(|pair| pair[1] == pair[0] + 1), "{numbers:?}");
        assert_eq!(*numbers.last().unwrap(), 39);
    }

    #[test]
    fn the_marks_survive_a_change_of_width() {
        let mut shell = Shell::new(40, 12, 100);
        session(&mut shell);
        let before = marks(&shell.term).len();
        for columns in [20, 8, 40, 100] {
            shell.term.resize(Size(columns, 12));
            let found = marks(&shell.term);
            assert_eq!(found.len(), before, "{columns} columns");
            for mark in found {
                assert!(shell.row(mark.line).starts_with('$'), "{columns} columns: {:?}", shell.row(mark.line));
            }
        }
    }

    #[test]
    fn a_window_that_is_sent_the_screen_again_has_the_marks_too() {
        let mut shell = Shell::new(40, 6, 100);
        session(&mut shell);
        let bytes = snapshot::snapshot(&mut shell.term, None);
        let mut fresh = Shell::new(40, 6, 100);
        osc::advance(&mut fresh.parser, &mut fresh.term, &mut fresh.taps, None, &bytes);
        assert_eq!(marks(&fresh.term), marks(&shell.term));
        assert!(!marks(&fresh.term).is_empty());
    }

    #[test]
    fn the_view_is_scrolled_to_put_a_row_at_its_top_as_far_as_the_history_goes() {
        let mut shell = Shell::new(40, 6, 100);
        for n in 0..30 {
            shell.feed(&format!("line {n}\r\n"));
        }
        let history = shell.term.grid().history_size() as i32;
        assert!(show_at_top(&mut shell.term, Line(-10)));
        assert_eq!(shell.term.grid().display_offset(), 10);
        assert!(!show_at_top(&mut shell.term, Line(-10)));
        assert!(show_at_top(&mut shell.term, Line(-1000)));
        assert_eq!(shell.term.grid().display_offset() as i32, history);
        // The view is already as far up as the history goes: a row above all of it moves nothing, and nothing is said to have moved.
        assert!(!show_at_top(&mut shell.term, Line(-1000)));
        assert_eq!(shell.term.grid().display_offset() as i32, history);
        // A row on the screen is shown by showing the screen.
        assert!(show_at_top(&mut shell.term, Line(2)));
        assert_eq!(shell.term.grid().display_offset(), 0);
    }

    #[test]
    fn what_is_not_a_prompt_of_its_own_is_not_marked() {
        // The prompt that asks for the rest of a command.
        let mut shell = Shell::new(40, 10, 100);
        shell.feed("\x1b]133;A;k=s\x07> \x1b]133;B\x07more\r\n");
        assert!(marks(&shell.term).is_empty());
        // A prompt inside a held update: the cursor is not where it ended.
        shell.feed("\x1b[?2026h\x1b]133;A\x07$ \x1b]133;B\x07");
        assert!(marks(&shell.term).is_empty());
        // A program that has a screen of its own has no prompt.
        shell.parser.stop_sync(&mut shell.term);
        shell.feed("\x1b[?1049h\x1b]133;A\x07$ \x1b]133;B\x07");
        assert!(marks(&shell.term).is_empty());
    }

    #[test]
    fn what_the_shell_says_of_a_command_is_written_into_its_prompts_mark_and_read_back() {
        let mut shell = Shell::new(40, 20, 100);
        shell.feed("\x1b]7;file://localhost/Users/me/a%20b%2Cc\x07");
        shell.taps.now = Some(1_000);
        shell.prompt("ls");
        shell.feed("\x1b]133;C\x07out\r\n");
        shell.taps.now = Some(1_250);
        shell.feed("\x1b]133;D;3\x07");
        shell.prompt("");
        let found = marks(&shell.term);
        assert_eq!(found.len(), 2);
        let first = &found[0];
        assert_eq!((first.up, first.column), (1, 2));
        assert_eq!((first.started, first.ended, first.exit), (Some(1_000), Some(1_250), Some(3)));
        assert_eq!(first.cwd.as_deref(), Some("/Users/me/a b,c"));
        // The prompt that waits says nothing of a command.
        assert_eq!((found[1].started, found[1].ended, found[1].exit), (None, None, None));
    }

    #[test]
    fn a_marks_id_says_what_it_holds_and_is_read_by_a_window_that_knows_less_or_more() {
        let mut mark = Mark::new(Line(4));
        mark.up = 2;
        mark.column = 3;
        mark.started = Some(1_700_000_000_000);
        mark.ended = Some(1_700_000_000_250);
        mark.exit = Some(-1);
        mark.cwd = Some("/tmp/\u{43f} x;y:z,w%".to_string());
        let id = mark.id();
        assert!(!id.contains([';', ':', ' ']), "{id}");
        assert_eq!(Mark::parse(Line(4), &id), mark);
        // The oldest ids said nothing more than how far up, and the newer may say what is not known here yet.
        assert_eq!(Mark::parse(Line(9), "up1"), Mark { up: 1, ..Mark::new(Line(9)) });
        assert_eq!(Mark::parse(Line(9), "up1,q77,s5,zz"), Mark { up: 1, started: Some(5), ..Mark::new(Line(9)) });
        assert_eq!(Mark::parse(Line(9), "up1,s,x,cx"), Mark { up: 1, ..Mark::new(Line(9)) });
        assert_eq!(Mark::parse(Line(9), "").up, 0);
        assert_eq!(decode(b"/a%20b%zz%4"), "/a b%zz%4");
    }

    #[test]
    fn the_folder_that_a_windows_shell_says_is_whole_and_the_drive_in_a_file_address_is_a_drive() {
        // From the root of a drive or of a computer, in quotes or not, written with `\` or with `/`.
        assert_eq!(windows_folder(br"C:\Users\me").as_deref(), Some(r"C:\Users\me"));
        assert_eq!(windows_folder(b"\"C:\\My Folder\\\"").as_deref(), Some(r"C:\My Folder\"));
        assert_eq!(windows_folder(b"d:/work/a b").as_deref(), Some(r"d:\work\a b"));
        assert_eq!(windows_folder(br"C:\").as_deref(), Some(r"C:\"));
        assert_eq!(windows_folder(br"\\server\share\x").as_deref(), Some(r"\\server\share\x"));
        assert_eq!(windows_folder("C:\\\u{43f}".as_bytes()).as_deref(), Some("C:\\\u{43f}"));
        // Not whole, not text, with a control character or a quote in it, or with nothing: none.
        let not = [&b""[..], b"\"\"", b"C:", b"C:x", b"Users\\me", b"/c/Users/me", b"\\\\", b"C:\\a\x01b", b"C:\\a\nb", b"C:\\\xff", b"1:\\x", b"\"C:\\x", b"C:\\x\""];
        for text in not {
            assert_eq!(windows_folder(text), None, "{:?}", String::from_utf8_lossy(text));
        }
        // The drive is the first part of the path of a file address, and the rest is the folder with its own separators.
        assert_eq!(drive_folder("/C:/Users/me").as_deref(), Some(r"C:\Users\me"));
        assert_eq!(drive_folder("/c:/x/").as_deref(), Some(r"c:\x\"));
        assert_eq!(drive_folder("/D:").as_deref(), Some(r"D:\"));
        assert_eq!(drive_folder("/D:/").as_deref(), Some(r"D:\"));
        assert_eq!(drive_folder("/C:/my proj/\u{43f}").as_deref(), Some("C:\\my proj\\\u{43f}"));
        for path in ["/tmp/x", "/", "", "C:/x", "/C/x", "/CD:/x", "/1:/x", "/C:x", "//server/share"] {
            assert_eq!(drive_folder(path), None, "{path}");
        }
    }

    /// An agent that writes the address of a file of Windows puts `file:///` in front of the path as it has it, with its backslashes (`file:///C:\Users\me\a.rs`): the drive is still the first part of the
    /// path and the rest is the folder, as it is with slashes. A colon that no separator of either kind follows is still no drive.
    #[test]
    fn a_path_of_an_address_with_the_backslashes_of_windows_after_its_drive_is_the_folder_that_it_says() {
        assert_eq!(drive_folder(r"/C:\Users\me").as_deref(), Some(r"C:\Users\me"));
        assert_eq!(drive_folder(r"/c:\x/y\z").as_deref(), Some(r"c:\x\y\z"), "the two kinds of separator in one path");
        assert_eq!(drive_folder(r"/D:\").as_deref(), Some(r"D:\"));
        assert_eq!(drive_folder("/C:\\my proj\\\u{43f}").as_deref(), Some("C:\\my proj\\\u{43f}"));
        for path in [r"\C:\x", r"/C:x\y", r"/CD:\x", r"/1:\x", r"/C\x"] {
            assert_eq!(drive_folder(path), None, "{path}");
        }
    }

    #[test]
    fn the_folder_that_a_shell_of_unix_on_windows_says_is_one_of_windows_where_it_is_on_a_drive_and_as_it_says_it_where_it_is_not() {
        // Git Bash has the drives under the root, WSL under `/mnt`; each is the folder with its drive in front, in upper case, with `\`.
        assert_eq!(unix_drive_folder("/c/Users/me").as_deref(), Some(r"C:\Users\me"));
        assert_eq!(unix_drive_folder("/D/work/a b").as_deref(), Some(r"D:\work\a b"));
        assert_eq!(unix_drive_folder("/c/Users/me/").as_deref(), Some(r"C:\Users\me"));
        assert_eq!(unix_drive_folder("/c/Users/\u{43f}").as_deref(), Some("C:\\Users\\\u{43f}"));
        assert_eq!(unix_drive_folder("/mnt/c/Users/me/my proj").as_deref(), Some(r"C:\Users\me\my proj"));
        assert_eq!(unix_drive_folder("/mnt/e/x").as_deref(), Some(r"E:\x"));
        // The drive itself: for sure under `/mnt`, and not by `/c` alone, which is as likely a folder of that name.
        assert_eq!(unix_drive_folder("/mnt/d").as_deref(), Some(r"D:\"));
        assert_eq!(unix_drive_folder("/mnt/d/").as_deref(), Some(r"D:\"));
        // WSL's own files are no folder of Windows, and what is not a drive or has an empty name, a `\` or a control character is as the shell said it.
        for path in [
            "/", "", "c/x", "/c", "/a", "/c/", "/tmp/x", "/home/me", "/Users/me", "/mnt", "/mnt/", "/mnt/wsl/x", "/mnt/cc/x", "/mnt/1/x", "/1/x", "/\u{43f}/x", "/c//x",
            "/mnt/c//x", r"/c/a\b", "/c/a\nb", "/mnt/c/a\u{1b}b", "/proc/1/cwd",
        ] {
            assert_eq!(unix_drive_folder(path), None, "{path:?}");
        }
    }

    #[test]
    fn the_folder_that_a_windows_shell_says_with_osc_9_9_is_written_into_the_mark_of_its_prompt_and_read_back() {
        let mut shell = Shell::new(60, 10, 100);
        shell.feed("\x1b]133;A;cursio\x1b\\\x1b]9;9;\"C:\\Users\\me\\my proj\"\x1b\\C:\\Users\\me\\my proj>\x1b]133;B;cursio\x1b\\dir\r\n");
        let found = marks(&shell.term);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].cwd.as_deref(), Some(r"C:\Users\me\my proj"));
        assert_eq!(shell.row(found[0].line), r"C:\Users\me\my proj>dir");
        // The folder goes down the id of the mark, which a window that is sent the screen again reads back from the cells.
        let bytes = snapshot::snapshot(&mut shell.term, None);
        let mut fresh = Shell::new(60, 10, 100);
        osc::advance(&mut fresh.parser, &mut fresh.term, &mut fresh.taps, None, &bytes);
        assert_eq!(marks(&fresh.term), found);
    }

    #[test]
    fn the_start_and_the_end_are_said_once_and_only_of_a_prompt_that_is_there() {
        let mut shell = Shell::new(40, 20, 100);
        // Nothing to say it of.
        assert!(!command_started(&mut shell.term, 1));
        assert!(command_ended(&mut shell.term, Some(0), 2).is_none());
        shell.prompt("ls");
        assert!(command_started(&mut shell.term, 10));
        assert!(!command_started(&mut shell.term, 11));
        assert_eq!(command_ended(&mut shell.term, Some(0), 20).map(|mark| (mark.started, mark.ended)), Some((Some(10), Some(20))));
        assert!(command_ended(&mut shell.term, Some(1), 30).is_none());
        assert_eq!(marks(&shell.term)[0].exit, Some(0));
        // Not on a screen of its own.
        shell.prompt("vim");
        shell.feed("\x1b[?1049h");
        assert!(!command_started(&mut shell.term, 40));
        assert!(command_ended(&mut shell.term, Some(0), 50).is_none());
    }

    #[test]
    fn the_name_of_a_run_stays_in_its_mark_through_the_end_and_a_picture_and_is_none_where_an_id_has_none() {
        let mut shell = Shell::new(40, 20, 100);
        shell.prompt("ls");
        assert!(command_started_as(&mut shell.term, 10, Some(u64::MAX)));
        assert_eq!(command_ended(&mut shell.term, Some(0), 20).map(|mark| (mark.started, mark.serial, mark.ended)), Some((Some(10), Some(u64::MAX), Some(20))));
        let found = marks(&shell.term);
        assert_eq!(found[0].serial, Some(u64::MAX), "the name is in the mark that the end was written into");
        // A window that is sent the screen again reads it back from the cells.
        let bytes = snapshot::snapshot(&mut shell.term, None);
        let mut fresh = Shell::new(40, 20, 100);
        osc::advance(&mut fresh.parser, &mut fresh.term, &mut fresh.taps, None, &bytes);
        assert_eq!(marks(&fresh.term), found);
        // The id of a build that has no name for its runs says none, and a part that is no number is no name.
        let line = alacritty_terminal::index::Line(0);
        assert_eq!(Mark::parse(line, "up0,s5,e9,x0").serial, None);
        assert_eq!(Mark::parse(line, "up0,s5,n77,e9").serial, Some(77));
        assert_eq!(Mark::parse(line, "up0,nxyz").serial, None);
    }

    #[test]
    fn the_name_of_a_run_is_left_out_of_an_id_that_it_would_make_too_long_to_be_a_mark() {
        let line = alacritty_terminal::index::Line(0);
        let mut mark = Mark::new(line);
        mark.started = Some(1_700_000_000_000);
        mark.serial = Some(u64::MAX);
        let part = format!(",n{}", u64::MAX).len();
        let bare = Mark { serial: None, cwd: Some(String::new()), ..mark.clone() }.id().len();
        // The name fits to the last character of the id, and is said.
        mark.cwd = Some("a".repeat(ID_LONGEST - part - bare));
        let id = mark.id();
        assert_eq!(id.len(), ID_LONGEST);
        assert_eq!(Mark::parse(line, &id).serial, Some(u64::MAX));
        // One character more of the folder, and the id is what it was before names: still a mark, and with none.
        mark.cwd = Some("a".repeat(ID_LONGEST - part - bare + 1));
        let id = mark.id();
        assert_eq!(id.len(), ID_LONGEST - part + 1);
        assert!(!id.contains(",n"), "{id}");
        assert_eq!(Mark::parse(line, &id).serial, None);
    }

    /// The CPU time this thread has spent on a core so far, ignoring time spent preempted on the scheduler run queue when
    /// the machine is busy with other work.
    #[cfg(unix)]
    fn thread_cpu() -> std::time::Duration {
        let mut at = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: `at` is a stack `timespec` populated in place by `clock_gettime`.
        assert_eq!(unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut at) }, 0);
        std::time::Duration::new(at.tv_sec as u64, at.tv_nsec as u32)
    }

    #[cfg(unix)]
    #[test]
    fn a_flood_of_starts_and_ends_costs_one_walk_of_the_history_and_not_one_each() {
        let mut shell = Shell::new(40, 20, 10_000);
        let mut bare = Shell::new(40, 20, 0);
        // Ten thousand rows of history with no prompt in them: what a `cat` of a file leaves behind.
        for n in 0..10_100 {
            shell.feed(&format!("line {n}\r\n"));
        }
        assert!(shell.term.grid().history_size() >= 10_000);
        for (name, said) in [("ends", "\x1b]133;D\x07"), ("starts", "\x1b]133;C\x07"), ("both", "\x1b]133;C\x07\x1b]133;D;1\x07")] {
            let flood = said.repeat(100_000);
            // Measured on the thread's own CPU clock against a screen with no history: one walk of 10,000 rows costs the
            // same as no history, whereas walking 10,000 rows for each of the 100,000 sequences costs ~150x as much (seconds
            // of CPU time), and OS preemption under load does not advance `CLOCK_THREAD_CPUTIME_ID`.
            let mut best = (std::time::Duration::MAX, std::time::Duration::from_millis(10));
            for _ in 0..3 {
                let began = thread_cpu();
                bare.feed(&flood);
                let without_history = thread_cpu().saturating_sub(began).max(std::time::Duration::from_millis(10));
                let began = thread_cpu();
                shell.feed(&flood);
                let with_history = thread_cpu().saturating_sub(began);
                if with_history < best.0 {
                    best = (with_history, without_history);
                }
                if with_history <= without_history * 5 {
                    break;
                }
            }
            let (took, baseline) = best;
            assert!(
                took <= baseline * 5,
                "100,000 {name} took {took:?} of thread CPU (no-history baseline {baseline:?})"
            );
        }
        // A prompt after it is marked as it ever was, with when its command began and how it ended.
        shell.taps.now = Some(5);
        shell.prompt("ls");
        shell.feed("\x1b]133;C\x07out\r\n");
        shell.taps.now = Some(9);
        shell.feed("\x1b]133;D;4\x07");
        let found = marks(&shell.term);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].started, found[0].ended, found[0].exit), (Some(5), Some(9), Some(4)));
    }

    #[test]
    fn what_was_said_of_commands_is_in_the_picture_of_the_screen_a_window_is_sent() {
        let mut shell = Shell::new(40, 6, 100);
        shell.feed("\x1b]7;file:///Users/me/proj\x07");
        shell.taps.now = Some(5);
        session(&mut shell);
        shell.feed("\x1b]133;C\x07");
        shell.taps.now = Some(9);
        shell.feed("\x1b]133;D;2\x07");
        let bytes = snapshot::snapshot(&mut shell.term, None);
        let mut fresh = Shell::new(40, 6, 100);
        osc::advance(&mut fresh.parser, &mut fresh.term, &mut fresh.taps, None, &bytes);
        assert_eq!(marks(&fresh.term), marks(&shell.term));
        assert!(marks(&fresh.term).iter().any(|mark| mark.exit == Some(2) && mark.cwd.as_deref() == Some("/Users/me/proj")));
    }

    #[test]
    fn a_question_whether_a_prompt_is_on_some_rows_is_answered_as_a_scan_of_them_would() {
        let mut marked = Shell::new(40, 6, 100);
        session(&mut marked);
        let mut bare = Shell::new(40, 6, 100);
        bare.feed("one\r\ntwo\r\nthree\r\nfour\r\nfive\r\nsix\r\nseven\r\n");
        let (mut yes, mut no) = ([0; 2], [0; 2]);
        for (which, shell) in [&marked, &bare].into_iter().enumerate() {
            let grid = shell.term.grid();
            // Rows beyond both ends too: what is asked about is a few rows below the screen, and there may be fewer.
            let (first, last) = (grid.topmost_line().0 - 2, grid.bottommost_line().0 + 2);
            for from in first..=last {
                for to in from - 1..=last {
                    let found = !scan(grid, Line(from), Line(to)).is_empty();
                    assert_eq!(any(grid, Line(from), Line(to)), found, "screen {which}, rows {from} to {to}");
                    if found { yes[which] += 1 } else { no[which] += 1 }
                }
            }
        }
        // Both answers were given on the screen that has prompts, and only no on the one that has none.
        assert!(yes[0] > 0 && no[0] > 0, "{yes:?} {no:?}");
        assert!(yes[1] == 0 && no[1] > 0, "{yes:?} {no:?}");
    }

    #[test]
    fn prompt_ranges_distinguish_historical_multiline_prompts_from_the_active_prompt() {
        let mut shell = Shell::new(60, 20, 100);
        shell.feed("\x1b]7;file://localhost/Users/me/cursio\x07");
        shell.taps.now = Some(1_000);
        shell.feed("\x1b]133;A\x07~/cursio on \u{e0a0} main [!] via \u{e7a8} v1.85.0\r\n\u{276f} \x1b]133;B\x07cargo test\r\n");
        shell.feed("\x1b]133;C\x07running 4 tests\r\ntest result: ok\r\n");
        shell.taps.now = Some(2_400);
        shell.feed("\x1b]133;D;0\x07");
        // Active multi-line prompt at the bottom, waiting for input.
        shell.feed("\x1b]133;A\x07~/cursio on \u{e0a0} main [!] via \u{e7a8} v1.85.0\r\n\u{276f} \x1b]133;B\x07");

        let ranges = prompt_ranges(&shell.term);
        assert_eq!(ranges.len(), 2);

        let first = &ranges[0];
        assert!(first.historical && !first.active);
        assert!(first.is_collapsible());
        assert_eq!(first.up, 1);
        assert_eq!(first.start_line, Line(0));
        assert_eq!(first.end_line, Line(1));
        assert_eq!(first.cwd.as_deref(), Some("/Users/me/cursio"));
        assert_eq!(first.exit, Some(0));
        assert_eq!(first.duration, Some(std::time::Duration::from_millis(1_400)));

        let active = &ranges[1];
        assert!(active.active && !active.historical);
        assert!(!active.is_collapsible(), "the active prompt is never collapsed");
        assert_eq!(active.up, 1);
        assert_eq!(active.start_line, Line(4));
        assert_eq!(active.end_line, Line(5));
    }
}
