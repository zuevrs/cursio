//! The master end of a pane's terminal on Windows, by the names that the rest of the program uses for it, and the words of what is not there yet.
//!
//! On macOS and Linux the master of a pane is a `std::fs::File` (`pty::Spawned::master`), and everything that reads a pane, types into it,
//! resizes it or hangs it up goes through that file and its descriptor. Windows has no such file: a pseudo-console (ConPTY) is made by
//! `CreatePseudoConsole` out of two pipes and is read, written, resized and ended by calls on its own handle. That is `os_conpty`, and
//! `WinPtyHandle` (the master) and `Process` (the shell, which `server::wait_pane` waits for) are its two types under the names that
//! the other files already use. What the part of Windows that is not written yet fails with is worded here, in `not_yet`, so that no file
//! words it differently. What a grid does when its console is resized is here too, in `resize_grid`, and what it does when the console's painting of the
//! new size is read, in `advance`.
//!
//! On macOS and Linux outside the tests nothing of this file is compiled.

#[cfg(windows)]
pub use crate::os_conpty::{Process, WinPtyHandle};

#[cfg(any(windows, any(test, test_support)))]
use alacritty_terminal::event::EventListener;
#[cfg(any(windows, any(test, test_support)))]
use alacritty_terminal::grid::Dimensions;
#[cfg(any(windows, any(test, test_support)))]
use alacritty_terminal::index::{Column, Line};
#[cfg(any(windows, any(test, test_support)))]
use alacritty_terminal::term::cell::{Flags, Hyperlink};
#[cfg(any(windows, any(test, test_support)))]
use alacritty_terminal::term::{Term, TermMode};
#[cfg(any(windows, any(test, test_support)))]
use alacritty_terminal::vte::ansi::{Handler, Processor, StdSyncHandler};
#[cfg(any(windows, any(test, test_support)))]
use std::io;
#[cfg(any(windows, any(test, test_support)))]
use std::sync::Mutex;
#[cfg(any(windows, any(test, test_support)))]
use std::time::{Duration, Instant};

/// The words of a thing that is not there on Windows yet, from one place so that no file words it differently: what it was, then
/// `is not available on Windows yet`. `what` is in lower case and says what was being done (`starting the browser on pipes`).
#[cfg(any(windows, any(test, test_support)))]
pub fn not_yet(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, format!("{what} is not available on Windows yet"))
}

/// A size in cells, as `Term::resize` is told it.
#[cfg(any(windows, any(test, test_support)))]
struct Cells {
    columns: usize,
    rows: usize,
}

#[cfg(any(windows, any(test, test_support)))]
impl Dimensions for Cells {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

/// A letter that no program writes, put in the first cell of a screen for the length of one `Term::resize` so that the row it was in is found.
#[cfg(any(windows, any(test, test_support)))]
const TOP: char = '\u{10FFFF}';

/// When each grid of this process that was given another size was given it, by the address of the grid (it does not move while it is fed), for `advance` to know that a
/// painting that a grid reads may be the answer of its console to the size: a console that paints its screen at any other time says what its grid has, and there is
/// nothing to mend, and the pane next to it, whose console was asked nothing, is not looked at. A grid is forgotten when the seconds of `PAINTS_WITHIN` are over.
#[cfg(any(windows, any(test, test_support)))]
static RESIZED: Mutex<Vec<(usize, Instant)>> = Mutex::new(Vec::new());

/// How long a painting is looked for after a grid was given another size: more than a console that is busy takes to read the signal and paint.
#[cfg(any(windows, any(test, test_support)))]
const PAINTS_WITHIN: Duration = Duration::from_secs(3);

/// The marks (`marks`) that the rows of a grid's screen had when its console began to paint the screen again, as `(row of the screen, the letters of the row, the mark)`, and when they were taken.
#[cfg(any(windows, any(test, test_support)))]
struct Lifted {
    grid: usize,
    at: Instant,
    marks: Vec<(i32, String, Hyperlink)>,
}

/// What the painting of a console writes over, by the address of the grid that is being painted (`lift_marks`, `restore_marks`): the first cell of a row that is written has no link any more, and the
/// first cell of a prompt's row is where its mark is. A grid is forgotten when its painting is over or when the seconds of `PAINTS_WITHIN` are.
#[cfg(any(windows, any(test, test_support)))]
static LIFTED: Mutex<Vec<Lifted>> = Mutex::new(Vec::new());

/// The grid of a pane is given the size that its console is given (the server does it for its grid and each window for its own).
///
/// A console that is resized paints its whole screen again from the first row (`ESC [ H`, then every row of it, each cleared to its end), and a
/// console has no history: it paints the rows it had, from the top, and empty ones below when it is taller. That is what ConPTY of Windows 11 sends
/// after `ResizePseudoConsole` (measured in `os_conpty/display_tests.rs`, with the flags of `CreatePseudoConsole` at 0: the note of `os_conpty` says what is known of the others).
/// `Term::resize` shows lines of the history above the old rows instead, with the cursor moved down by as many, when the screen is made taller or a
/// new width joins lines that were wrapped, and the painting that follows writes over exactly those lines: they were in neither the history nor on
/// the screen after it, a few lines gone at each resize. So the row that was at the top of the screen is found again after `Term::resize` (by a
/// letter put in its first cell, see `TOP`), the rows above it are scrolled back into the history, and the cursor goes up with them: the rows are where
/// the console will paint them. Rows are given before columns, which is the order of `Grid::resize` also, in a call of their own when both change,
/// so that what the first call took from the history is put back before the second joins lines. A screen that has nothing above its top row after
/// the call (it was made smaller, or neither taller nor joining) is as it always was. The console takes its size later than the grid does, and what a program
/// printed in between is met when the console's painting is read (`advance`).
#[cfg(any(windows, any(test, test_support)))]
pub fn resize_grid<T: EventListener>(term: &mut Term<T>, columns: usize, rows: usize) {
    let (was_columns, was_rows) = (term.columns(), term.screen_lines());
    if (columns, rows) != (was_columns, was_rows) {
        let (grid, now) = (known_by(term), Instant::now());
        let mut resized = RESIZED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        resized.retain(|&(other, at)| other != grid && now.saturating_duration_since(at) < PAINTS_WITHIN);
        resized.push((grid, now));
        drop(resized);
        // The marks that were lifted for a painting of the size before are of rows that the console does not paint any more.
        LIFTED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).retain(|lifted| lifted.grid != grid);
    }
    if columns != was_columns && rows != was_rows {
        resize_keeping_history(term, Cells { columns: was_columns, rows });
    }
    resize_keeping_history(term, Cells { columns, rows });
}

#[cfg(any(windows, any(test, test_support)))]
fn resize_keeping_history<T: EventListener>(term: &mut Term<T>, size: Cells) {
    if (size.columns, size.rows) == (term.columns(), term.screen_lines()) {
        return;
    }
    let letter = std::mem::replace(&mut term.grid_mut()[Line(0)][Column(0)].c, TOP);
    term.resize(size);
    let grid = term.grid_mut();
    // The screen first, from its top; the history after it, from its newest line, in case the row went up into it (with its letter, wherever it is).
    let screen = grid.screen_lines() as i32;
    let found = (0..screen)
        .chain((grid.topmost_line().0..0).rev())
        .find_map(|line| (0..grid.columns()).find(|&column| grid[Line(line)][Column(column)].c == TOP).map(|column| (line, column)));
    let Some((line, column)) = found else { return };
    grid[Line(line)][Column(column)].c = letter;
    if line > 0 {
        scroll_into_history(term, line as usize);
    }
}

/// The name that a grid is known by in `RESIZED`.
#[cfg(any(windows, any(test, test_support)))]
fn known_by<T: EventListener>(term: &Term<T>) -> usize {
    std::ptr::from_ref(term) as usize
}

/// Whether the grid known as `grid` was given another size not long ago (`RESIZED`).
#[cfg(any(windows, any(test, test_support)))]
fn resized_lately(grid: usize) -> bool {
    was_resized(&RESIZED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()), grid, Instant::now())
}

/// Whether `resized` says that the grid known as `grid` was given another size within `PAINTS_WITHIN` of `now`.
#[cfg(any(windows, any(test, test_support)))]
fn was_resized(resized: &[(usize, Instant)], grid: usize, now: Instant) -> bool {
    resized.iter().any(|&(other, at)| other == grid && now.saturating_duration_since(at) < PAINTS_WITHIN)
}

/// The first `rows` rows of the screen are scrolled into the history, and the cursor (and the one that is saved) goes up with them, so that every row is
/// where it was among the rows that are left.
#[cfg(any(windows, any(test, test_support)))]
fn scroll_into_history<T: EventListener>(term: &mut Term<T>, rows: usize) {
    term.scroll_up(rows);
    term.move_up(rows);
    let saved = &mut term.grid_mut().saved_cursor.point.line;
    *saved = Line((saved.0 - rows as i32).max(0));
}

/// What a console says to bring the cursor to the first row, in the two ways it is written: the painting of its whole screen begins there.
#[cfg(any(windows, any(test, test_support)))]
const HOMES: [&[u8]; 2] = [b"\x1b[H", b"\x1b[1;1H"];

/// How many of the first rows of a painting are looked for among the rows of the grid.
#[cfg(any(windows, any(test, test_support)))]
const WITNESSES: usize = 3;

/// The most that is held back of a painting that is cut (`advance`): the first rows of a screen of letters that are four bytes long and four hundred wide are under it. Where a
/// painting is cut after more than this it is given as it comes, and is not met.
#[cfg(any(windows, any(test, test_support)))]
const MOST_HELD: usize = 8192;

/// Gives the emulator what a console said, and meets on the way the painting that follows a resize (`mend`): the console hides the cursor and, when it has printed since it
/// painted last, takes it to the last row for a line feed there, and then it says `ESC [ H` and its rows (both are seen of ConPTY of Windows 11, `os_conpty/resize_loss_tests.rs`).
/// Where there is no such painting it is `Processor::advance`.
///
/// A pipe gives what it holds when it is read, and that is not where a painting ends: a read may end inside the `ESC [ H` (it ends with `ESC [`, and the next begins with `H`) or
/// after it and before the rows that tell where the painting is (`is_cut`), and a painting that is met by what a read holds does not know that. So where the grid was resized lately,
/// the console is painting (it has hidden its cursor, and the screen is not a program's), and the read ends so, what there is from the `ESC` of the `ESC [ H` to its end is
/// not given to the emulator but kept in `held`, and is put before what is read next: the emulator is given the same bytes in the same order, a read later, and the painting is
/// met whole. What is kept is a piece of a sequence or of the first rows of a painting, which show nothing until more of them come, and no more than `MOST_HELD` bytes.
///
/// The painting writes over the first cell of every row, and the mark of a prompt is a link in that cell (`marks`): written over, a row is no prompt, and the command typed at it is none that
/// a quote can go back to (`excerpt`), the end of a command that was running is said of no command (`osc::Finished`), and the next command that is said to have begun finds no prompt of its own.
/// So the marks of the screen are lifted where the painting is met (`lift_marks`) and each is put back (`restore_marks`) on the row that the console has painted with the same letters, in the read
/// that holds the rows or in the ones after it, until the console shows its cursor.
#[cfg(any(windows, any(test, test_support)))]
pub fn advance<T: EventListener>(parser: &mut Processor<StdSyncHandler>, term: &mut Term<T>, held: &mut Vec<u8>, bytes: &[u8]) {
    let joined;
    let bytes = if held.is_empty() {
        bytes
    } else {
        joined = [held.as_slice(), bytes].concat();
        held.clear();
        joined.as_slice()
    };
    let (mut from, mut scan) = (0, 0);
    while let Some(offset) = bytes[scan..].iter().position(|&byte| byte == 0x1b) {
        let at = scan + offset;
        let rest = &bytes[at..];
        let home = HOMES.iter().find(|home| rest.starts_with(home));
        // What is left of the read is the beginning of one of them, and no more: the read ended inside it.
        let begins_home = home.is_none() && HOMES.iter().any(|home| home.starts_with(rest));
        if home.is_some() || begins_home {
            parser.advance(term, &bytes[from..at]);
            from = at;
            // Under a held update the bytes before it have not been acted on yet, and the rows are not the ones that the painting is about to write over.
            if parser.sync_bytes_count() == 0 && resized_lately(known_by(term)) {
                let painting = home.map_or(&[][..], |home| &rest[home.len()..]);
                if painting_is_under_way(term) && rest.len() <= MOST_HELD && (begins_home || is_cut(painting)) {
                    held.extend_from_slice(rest);
                    restore_marks(term);
                    crate::scrollback_kept::keep(term);
                    return;
                }
                if home.is_some() {
                    mend(term, painting);
                    lift_marks(term);
                }
            }
        }
        scan = at + 1;
    }
    parser.advance(term, &bytes[from..]);
    restore_marks(term);
    crate::scrollback_kept::keep(term);
}

/// Whether the console is painting its screen now: it hides its cursor to do it, and a program that is on a screen of its own has none that a console paints over.
#[cfg(any(windows, any(test, test_support)))]
fn painting_is_under_way<T: EventListener>(term: &Term<T>) -> bool {
    !term.mode().intersects(TermMode::ALT_SCREEN | TermMode::SHOW_CURSOR)
}

/// The marks of the rows of the screen, with the letters of each row, are taken out of the grid as the painting of its console is met and before its rows are given to the emulator, for `restore_marks`.
/// Where the marks of this grid are lifted already (a second painting in the read of the first), what is on the screen is what the first wrote, and has none.
#[cfg(any(windows, any(test, test_support)))]
fn lift_marks<T: EventListener>(term: &Term<T>) {
    if !painting_is_under_way(term) {
        return;
    }
    let (grid, now) = (known_by(term), Instant::now());
    let mut lifted = LIFTED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    lifted.retain(|other| now.saturating_duration_since(other.at) < PAINTS_WITHIN);
    if lifted.iter().any(|other| other.grid == grid) {
        return;
    }
    let cells = term.grid();
    let marks: Vec<(i32, String, Hyperlink)> = (0..term.screen_lines() as i32)
        .filter_map(|line| {
            let link = cells[Line(line)][Column(0)].hyperlink().filter(|_| crate::marks::any(cells, Line(line), Line(line)))?;
            Some((line, row_text(term, line as usize), link))
        })
        .collect();
    if !marks.is_empty() {
        lifted.push(Lifted { grid, at: now, marks });
    }
}

/// A mark that was lifted goes back to the first cell of its row of the screen when the console has painted that row with the letters that it had and the cell has no link (a program's, or the
/// mark of a prompt that the shell said again, is not taken from). A row that is not painted yet has its mark, and one that is painted with other letters is no prompt that was there, so a mark
/// is never put on a row of other words. The marks of a grid are let go of when the console shows its cursor again, which ends the painting, when a program takes a screen of its own, and when the
/// seconds of `PAINTS_WITHIN` are over.
#[cfg(any(windows, any(test, test_support)))]
fn restore_marks<T: EventListener>(term: &mut Term<T>) {
    let grid = known_by(term);
    let mut lifted = LIFTED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(at) = lifted.iter().position(|other| other.grid == grid) else { return };
    if Instant::now().saturating_duration_since(lifted[at].at) >= PAINTS_WITHIN || term.mode().contains(TermMode::ALT_SCREEN) {
        lifted.remove(at);
        return;
    }
    for (line, letters, mark) in &lifted[at].marks {
        let unlinked = term.grid()[Line(*line)][Column(0)].hyperlink().is_none();
        if unlinked && row_text(term, *line as usize) == *letters {
            term.grid_mut()[Line(*line)][Column(0)].set_hyperlink(Some(mark.clone()));
        }
    }
    if !painting_is_under_way(term) {
        lifted.remove(at);
    }
}

/// The grid is given its size at once and the console takes it when it reads the signal, and a program that prints in between is scrolling a console that
/// still has its old size: a line there scrolls the rows that the grid, when it has more of them now, has room for, and so the rows at its top, which the
/// painting is about to write over, are rows that the console no longer has (the lines that scrolled off its top are in neither the history nor on the
/// screen after it, a number lost at a resize of a pane that is printing). The rows that the painting begins with are looked for in the grid, and when they
/// are its rows from the `top`th and from no other (so that the lines of a console that repeats itself are not guessed), the `top` rows above them are
/// scrolled into the history first, as the console scrolled them off. A painting that is the rows the grid has, or that is not rows it has, leaves it as it is.
#[cfg(any(windows, any(test, test_support)))]
fn mend<T: EventListener>(term: &mut Term<T>, painting: &[u8]) {
    // The screen of a program has no history to scroll into.
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return;
    }
    // A painting that begins with an empty row (a cleared screen) is no rows to look for: they are everywhere.
    let painted = painted_rows(painting, WITNESSES);
    if painted.first().is_none_or(String::is_empty) {
        return;
    }
    let shown: Vec<String> = (0..term.screen_lines()).map(|line| row_text(term, line)).collect();
    let tops: Vec<usize> =
        (0..shown.len()).filter(|&top| painted.iter().enumerate().all(|(at, row)| shown.get(top + at) == Some(row))).collect();
    if let [top] = tops.as_slice()
        && *top > 0
    {
        scroll_into_history(term, *top);
    }
}

/// The text of the first `most` rows that a painting gives, each of them as far as the line feed that ends it (a row that is cut is not one) and without the
/// sequences that draw it. It stops where it meets what it does not know, which is where the console puts the cursor when it is done.
#[cfg(any(windows, any(test, test_support)))]
fn painted_rows(painting: &[u8], most: usize) -> Vec<String> {
    scan_painting(painting, most).0
}

/// Whether a painting that has been read as far as `painting` is to be read further before it can be told where its rows are (`advance` holds it back for that): the rows of
/// what there is are fewer than `WITNESSES` and it ends where something was not ended (a letter, a sequence, a row) or where nothing is yet, and its first row, when it has one,
/// is a row to look for (an empty one is none, and a painting that begins so is let be).
#[cfg(any(windows, any(test, test_support)))]
fn is_cut(painting: &[u8]) -> bool {
    let (rows, ran_out) = scan_painting(painting, WITNESSES);
    ran_out && rows.len() < WITNESSES && rows.first().is_none_or(|row| !row.is_empty())
}

/// `painted_rows`, and whether what it read was all of `painting` without meeting what it does not know and before it had `most` rows: more of the painting may add rows.
#[cfg(any(windows, any(test, test_support)))]
fn scan_painting(painting: &[u8], most: usize) -> (Vec<String>, bool) {
    let mut rows = Vec::new();
    let mut row = String::new();
    let mut at = 0;
    let mut ran_out = false;
    while at < painting.len() && rows.len() < most {
        match painting[at] {
            0x1b => {
                // `ESC` alone is the beginning of one that is read later.
                let Some(sequence) = painting[at..].strip_prefix(b"\x1b[") else {
                    ran_out = painting.len() - at == 1;
                    break;
                };
                let Some(end) = sequence.iter().position(|byte| (0x40..=0x7e).contains(byte)) else {
                    ran_out = true;
                    break;
                };
                match sequence[end] {
                    // Cleared to the end of the row, or a colour: the letters are the same.
                    b'K' | b'm' => {}
                    // Moved to the right, over blanks that it does not write.
                    b'C' => {
                        let count = std::str::from_utf8(&sequence[..end]).ok().and_then(|digits| digits.parse::<usize>().ok()).unwrap_or(1);
                        row.push_str(&" ".repeat(count.min(1000)));
                    }
                    _ => break,
                }
                at += 2 + end + 1;
            }
            b'\r' => at += 1,
            b'\n' => {
                rows.push(row.trim_end().to_string());
                row.clear();
                at += 1;
            }
            byte if byte < 0x20 => break,
            _ => {
                let end = painting[at..].iter().position(|&byte| byte < 0x20).map_or(painting.len(), |place| at + place);
                let text = match std::str::from_utf8(&painting[at..end]) {
                    Ok(text) => text,
                    Err(error) => {
                        // A letter of which what there is of it is the beginning, and no more.
                        ran_out = end == painting.len() && error.error_len().is_none();
                        break;
                    }
                };
                row.push_str(text);
                at = end;
            }
        }
    }
    // All of it was read, and what is wanted of it is not all there.
    ran_out |= at >= painting.len() && rows.len() < most;
    (rows, ran_out)
}

/// The letters of a row of the screen, without the empty cells at its end. A mark that the grid keeps with the letter before it (an accent that is a character of its own, a variation
/// selector, a joiner) is one of them, as the console paints it in the row that `painted_rows` reads: a row that has one is not met among the rows of the grid else.
#[cfg(any(windows, any(test, test_support)))]
fn row_text<T: EventListener>(term: &Term<T>, line: usize) -> String {
    let grid = term.grid();
    let row = &grid[Line(line as i32)];
    let text: String = (0..grid.columns())
        .map(|column| &row[Column(column)])
        .filter(|cell| !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER))
        .flat_map(|cell| std::iter::once(cell.c).chain(cell.zerowidth().into_iter().flatten().copied()))
        .collect();
    text.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::term::Osc52;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

    fn said(error: &io::Error) -> String {
        assert_eq!(error.kind(), io::ErrorKind::Unsupported, "{error}");
        error.to_string()
    }

    #[test]
    fn the_words_are_what_was_being_done_and_that_it_is_not_there_yet_on_windows() {
        assert_eq!(said(&not_yet("starting the browser on pipes")), "starting the browser on pipes is not available on Windows yet");
        let line = not_yet("a thing").to_string();
        assert!(line.is_ascii() && !line.contains("os error") && !line.ends_with('.'), "{line}");
    }

    /// What a console holds of what it was given to show: the lines of its screen (the last of them is the one with the cursor in it) and no
    /// history. It shows them cut into rows as wide as it is; made smaller it keeps the rows at the bottom, made larger it has the rows it had.
    /// Told to paint again it gives its rows from the first, whatever its size, which is all that it can.
    struct Console {
        columns: usize,
        rows: usize,
        held: Vec<String>,
    }

    impl Console {
        fn say(&mut self, text: &str) {
            self.held.last_mut().expect("a line").push_str(text);
        }

        fn newline(&mut self) {
            self.held.push(String::new());
            self.fit();
        }

        fn resized(&mut self, columns: usize, rows: usize) {
            (self.columns, self.rows) = (columns, rows);
            self.fit();
        }

        /// The lines it holds, each one cut every `columns` letters (an empty line is a row).
        fn cut(&self) -> Vec<String> {
            let mut rows = Vec::new();
            for line in &self.held {
                let letters: Vec<char> = line.chars().collect();
                if letters.is_empty() {
                    rows.push(String::new());
                }
                rows.extend(letters.chunks(self.columns).map(|row| row.iter().collect::<String>()));
            }
            rows
        }

        /// What does not fit is lost from the top.
        fn fit(&mut self) {
            while self.held.len() > 1 && self.cut().len() > self.rows {
                self.held.remove(0);
            }
        }

        fn paint(&self) -> String {
            self.paint_from("\x1b[?25l\x1b[H")
        }

        /// The painting that ConPTY of Windows 11 gives when its program has printed since it painted last (measured in `os_conpty/resize_loss_tests.rs`): the
        /// cursor is hidden and taken to the last row, a line feed there scrolls what the emulator has by a line, and then the rows are painted from the first.
        fn paint_after_scrolling(&self) -> String {
            self.paint_from(&format!("\x1b[?25l\x1b[{};1H\n\x1b[H", self.rows))
        }

        fn paint_from(&self, prelude: &str) -> String {
            let shown = self.cut();
            let mut bytes = String::from(prelude);
            for row in 0..self.rows {
                if row > 0 {
                    bytes.push_str("\r\n");
                }
                bytes.push_str(shown.get(row).map_or("", String::as_str));
                bytes.push_str("\x1b[K");
            }
            let cursor = shown.last().map_or(0, |row| row.chars().count());
            bytes.push_str(&format!("\x1b[{};{}H\x1b[?25h", shown.len(), cursor + 1));
            bytes
        }
    }

    /// A grid and a console that are given the same output, as a pane has them.
    struct Pane {
        term: Term<VoidListener>,
        parser: Processor<StdSyncHandler>,
        taps: crate::osc::Taps,
        console: Console,
    }

    impl Pane {
        /// A pane of the size that has had nothing printed in it.
        fn new(columns: usize, rows: usize) -> Pane {
            let term = Term::new(crate::osc::emulator(100, Osc52::OnlyCopy), &Cells { columns, rows }, VoidListener);
            Pane { term, parser: Processor::new(), taps: crate::osc::Taps::default(), console: Console { columns, rows, held: vec![String::new()] } }
        }

        /// A pane of the size that has printed `line 1` to `line N` and then the lines of `then`, and shows a prompt.
        fn at_a_prompt(columns: usize, rows: usize, lines: u32, then: &[&str]) -> Pane {
            let mut pane = Pane::new(columns, rows);
            for number in 1..=lines {
                pane.line(&format!("line {number}"));
            }
            for text in then {
                pane.line(text);
            }
            pane.say("> ");
            pane
        }

        /// A pane of the size that has printed `line 1` to `line N`, and has the cursor at the start of the row after them, as a program that is still printing leaves it.
        fn printing(columns: usize, rows: usize, lines: u32) -> Pane {
            let mut pane = Pane::new(columns, rows);
            for number in 1..=lines {
                pane.line(&format!("line {number}"));
            }
            pane
        }

        /// What the pane reads, as the window and the server read it.
        fn feed(&mut self, text: &str) {
            crate::osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, text.as_bytes());
        }

        fn say(&mut self, text: &str) {
            self.feed(text);
            self.console.say(text);
        }

        fn line(&mut self, text: &str) {
            self.say(text);
            self.feed("\r\n");
            self.console.newline();
        }

        /// What the server does when it is told another size: the grid, then the console, which paints its screen again.
        fn resize(&mut self, columns: usize, rows: usize) {
            resize_grid(&mut self.term, columns, rows);
            self.console.resized(columns, rows);
            let picture = self.console.paint();
            self.feed(&picture);
            assert_eq!((self.term.columns(), self.term.screen_lines()), (columns, rows));
        }

        /// What happens to a pane whose program is printing: the grid is given the size at once and the console takes it when it reads the signal (the server tells
        /// it after the grid, and a console that is busy reads it late), so that the lines in `printed` are written by a console that still has its old size, and each
        /// of them scrolls it. Then the console paints its screen again.
        fn resize_before_the_console_knows(&mut self, columns: usize, rows: usize, printed: &[String]) {
            self.resize_before_the_console_knows_painting(columns, rows, printed, false);
        }

        /// The same, and the console paints as it does when it has printed since it painted last (`Console::paint_after_scrolling`) where `scrolled_first` is said.
        fn resize_before_the_console_knows_painting(&mut self, columns: usize, rows: usize, printed: &[String], scrolled_first: bool) {
            self.resize_and_paint_in_reads(columns, rows, printed, scrolled_first, None);
        }

        /// The same, and the painting is read in two reads, the first of `cut` of its bytes (none: it is read whole). What the painting is in bytes is given back.
        fn resize_and_paint_in_reads(&mut self, columns: usize, rows: usize, printed: &[String], scrolled_first: bool, cut: Option<usize>) -> usize {
            resize_grid(&mut self.term, columns, rows);
            for text in printed {
                self.line(text);
            }
            self.console.resized(columns, rows);
            let picture = if scrolled_first { self.console.paint_after_scrolling() } else { self.console.paint() };
            match cut {
                Some(at) => {
                    self.feed(&picture[..at]);
                    self.feed(&picture[at..]);
                }
                None => self.feed(&picture),
            }
            assert_eq!((self.term.columns(), self.term.screen_lines()), (columns, rows));
            picture.len()
        }

        /// Every row, from the oldest line of the history to the last of the screen that has anything in it.
        fn rows(&self) -> Vec<String> {
            let grid = self.term.grid();
            let mut rows: Vec<String> = (grid.topmost_line().0..=grid.bottommost_line().0)
                .map(|line| (0..grid.columns()).map(|column| grid[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string())
                .collect();
            while rows.last().is_some_and(String::is_empty) {
                rows.pop();
            }
            rows
        }
    }

    /// The rows of a pane that has printed `line 1` to `line N` and then `then`, and shows a prompt.
    fn rows_of(lines: u32, then: &[&str]) -> Vec<String> {
        (1..=lines).map(|number| format!("line {number}")).chain(then.iter().map(|row| row.to_string())).chain([">".to_string()]).collect()
    }

    #[test]
    fn a_grid_given_more_rows_and_painted_again_from_its_first_row_by_its_console_has_every_line_once_and_in_order() {
        for (columns, rows) in [(20, 9), (30, 9), (20, 40), (35, 20)] {
            let mut pane = Pane::at_a_prompt(20, 6, 20, &[]);
            assert_eq!(pane.rows(), rows_of(20, &[]), "before the resize");
            pane.resize(columns, rows);
            assert_eq!(pane.rows(), rows_of(20, &[]), "{columns}x{rows}: the lines that scrolled off");
        }
    }

    #[test]
    fn a_grid_given_more_rows_than_it_has_history_for_has_every_line_once_and_keeps_the_history_it_had() {
        for (lines, rows) in [(8, 12), (8, 40), (3, 12)] {
            let mut pane = Pane::at_a_prompt(20, 6, lines, &[]);
            let held = pane.term.history_size();
            pane.resize(20, rows);
            assert_eq!(pane.rows(), rows_of(lines, &[]), "{lines} lines, {rows} rows");
            assert_eq!(pane.term.history_size(), held, "{lines} lines, {rows} rows: the lines that scrolled off are still the history");
        }
    }

    #[test]
    fn a_grid_made_smaller_and_then_larger_again_has_every_line_once_and_in_order_after_each_painting() {
        let mut pane = Pane::at_a_prompt(20, 9, 20, &[]);
        for (columns, rows) in [(20, 4), (20, 9), (24, 5), (24, 12), (20, 6), (20, 9)] {
            pane.resize(columns, rows);
            assert_eq!(pane.rows(), rows_of(20, &[]), "{columns}x{rows}");
        }
    }

    #[test]
    fn a_grid_made_wider_where_a_wrapped_line_is_joined_has_every_line_once_and_keeps_the_history_it_had() {
        let long = "x".repeat(25);
        let mut pane = Pane::at_a_prompt(10, 6, 20, &[&long]);
        assert_eq!(pane.rows(), rows_of(20, &["xxxxxxxxxx", "xxxxxxxxxx", "xxxxx"]), "before the resize: three rows of a line of 25 letters");
        let held = pane.term.history_size();
        for (columns, rows) in [(30, 6), (30, 6), (40, 6)] {
            pane.resize(columns, rows);
            assert_eq!(pane.rows(), rows_of(20, &[&long]), "{columns}x{rows}: the line is one row, and the two lines that were pulled in by it are in the history");
            assert_eq!(pane.term.history_size(), held, "{columns}x{rows}: the lines that scrolled off are still the history");
        }
    }

    /// `line 21` and the lines after it, as many as `count`.
    fn printed_after_twenty(count: u32) -> Vec<String> {
        (21..21 + count).map(|number| format!("line {number}")).collect()
    }

    #[test]
    fn lines_that_a_console_scrolled_off_before_it_painted_its_new_size_are_in_the_history_and_none_is_lost() {
        for (columns, rows) in [(20, 9), (30, 12), (20, 40), (35, 6), (20, 4)] {
            for count in 0..=4 {
                let mut pane = Pane::printing(20, 6, 20);
                pane.resize_before_the_console_knows(columns, rows, &printed_after_twenty(count));
                let every: Vec<String> = (1..=20 + count).map(|number| format!("line {number}")).collect();
                assert_eq!(pane.rows(), every, "{columns}x{rows}, {count} lines printed before the console took its size");
            }
        }
    }

    #[test]
    fn lines_that_a_console_scrolled_off_and_a_line_feed_that_it_said_before_painting_are_in_the_history_and_none_is_lost_or_said_twice() {
        // What ConPTY says after a resize of a pane that is printing: the cursor taken to the last row, a line feed there, the first row, the rows (the sizes are those that make the grid taller).
        for (columns, rows) in [(20, 9), (30, 12), (20, 40)] {
            for count in 1..=4 {
                let mut pane = Pane::printing(20, 6, 20);
                pane.resize_before_the_console_knows_painting(columns, rows, &printed_after_twenty(count), true);
                let every: Vec<String> = (1..=20 + count).map(|number| format!("line {number}")).collect();
                assert_eq!(pane.rows(), every, "{columns}x{rows}, {count} lines printed before the console took its size");
            }
        }
    }

    #[test]
    fn a_pane_that_is_resized_over_and_over_while_it_prints_has_every_line_once_and_in_order() {
        let mut pane = Pane::printing(20, 6, 20);
        let mut next = 21;
        for (index, (columns, rows)) in [(24, 12), (20, 8), (30, 30), (20, 6), (22, 14), (20, 9)].into_iter().cycle().take(18).enumerate() {
            let printed: Vec<String> = (next..next + (index as u32 % 3)).map(|number| format!("line {number}")).collect();
            next += printed.len() as u32;
            pane.resize_before_the_console_knows(columns, rows, &printed);
            pane.line(&format!("line {next}"));
            next += 1;
            let every: Vec<String> = (1..next).map(|number| format!("line {number}")).collect();
            assert_eq!(pane.rows(), every, "resize {index} to {columns}x{rows}");
        }
    }

    #[test]
    fn a_painting_that_is_none_of_the_rows_of_the_grid_leaves_the_history_as_it_was() {
        let mut pane = Pane::printing(20, 6, 20);
        resize_grid(&mut pane.term, 20, 9);
        let held = pane.term.history_size();
        pane.feed("\x1b[?25l\x1b[Hone\x1b[K\r\ntwo\x1b[K\r\nthree\x1b[K\r\nfour\x1b[K\r\nfive\x1b[K\x1b[5;5H\x1b[?25h");
        assert_eq!(pane.term.history_size(), held);
    }

    #[test]
    fn a_painting_of_rows_that_the_grid_has_twice_leaves_the_history_as_it_was() {
        let mut pane = Pane::new(20, 9);
        for _ in 0..12 {
            pane.line("same");
        }
        resize_grid(&mut pane.term, 20, 11);
        let held = pane.term.history_size();
        pane.feed("\x1b[?25l\x1b[Hsame\x1b[K\r\nsame\x1b[K\r\nsame\x1b[K\r\nsame\x1b[K\x1b[4;5H\x1b[?25h");
        assert_eq!(pane.term.history_size(), held, "the rows could begin at any of them");
    }

    #[test]
    fn a_painting_that_begins_with_an_empty_row_leaves_the_history_as_it_was() {
        // Eight rows, of which the last three are empty and are nowhere else: they would be found, if empty rows were looked for.
        let mut pane = Pane::printing(20, 6, 20);
        resize_grid(&mut pane.term, 20, 8);
        assert_eq!(row_text(&pane.term, 4), "line 20");
        assert!((5..8).all(|line| row_text(&pane.term, line).is_empty()), "the last three rows are empty");
        let held = pane.term.history_size();
        pane.feed("\x1b[?25l\x1b[H\x1b[K\r\n\x1b[K\r\n\x1b[K\r\n\x1b[K\x1b[1;1H\x1b[?25h");
        assert_eq!(pane.term.history_size(), held, "a cleared screen is not rows to look for");
    }

    #[test]
    fn a_painting_is_looked_for_in_the_seconds_after_a_resize_of_that_grid_and_not_when_none_has_been_made_or_long_ago() {
        let (grid, other, at) = (1, 2, Instant::now());
        assert!(was_resized(&[(other, at), (grid, at)], grid, at + Duration::from_millis(500)));
        assert!(was_resized(&[(grid, at)], grid, at), "as soon as it was resized");
        assert!(!was_resized(&[(grid, at)], grid, at + PAINTS_WITHIN), "after the seconds that are given");
        assert!(!was_resized(&[], grid, at), "a grid that was never resized");
        assert!(!was_resized(&[(other, at)], grid, at), "another grid was resized, and not this one");
    }

    #[test]
    fn a_painting_is_met_in_the_grid_that_was_resized_and_is_written_as_it_is_in_the_pane_next_to_it_that_was_not() {
        // The rows of a console that has scrolled by a line, painted from the first row: where the grid was resized they are its rows from the second, and the row above them,
        // which the painting writes over, is scrolled into the history first; where it was not, nobody has asked its console anything, and the rows are written as they are.
        let painting = "\x1b[?25l\x1b[Hline 17\x1b[K\r\nline 18\x1b[K\r\nline 19\x1b[K\r\nline 20\x1b[K\r\n\x1b[K\x1b[5;1H\x1b[?25h";
        let (mut resized, mut next_to_it) = (Pane::printing(20, 6, 20), Pane::printing(20, 6, 20));
        resize_grid(&mut resized.term, 20, 9);
        resized.feed(painting);
        next_to_it.feed(painting);
        let every: Vec<String> = (1..=20).map(|number| format!("line {number}")).collect();
        assert_eq!(resized.rows(), every, "the grid that was resized has the line that the console scrolled off");
        let written: Vec<String> = (1..=20).filter(|&number| number != 16).map(|number| format!("line {number}")).collect();
        assert_eq!(next_to_it.rows(), written, "the grid that was not is as the painting says");
    }

    #[test]
    fn what_a_painting_says_of_its_rows_is_their_letters_and_nothing_that_draws_them() {
        let painting = "\x1b[1;31mred\x1b[0m and\x1b[3Cmore\x1b[K\r\n\x1b[Kempty above\x1b[K\r\ncut".as_bytes();
        assert_eq!(painted_rows(painting, 3), ["red and   more", "empty above"], "a row that is not ended is not one");
        assert_eq!(painted_rows(painting, 1), ["red and   more"]);
        assert_eq!(painted_rows(b"one\r\n\x1b[2;3Hmoved\r\ntwo\r\n", 3), ["one"], "it stops at a sequence that it does not know");
        assert_eq!(painted_rows(b"one\r\n\x07bell\r\n", 3), ["one"], "and at a control that it does not know");
        assert_eq!(painted_rows("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}\x1b[K\r\n".as_bytes(), 1), ["\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}"]);
        assert!(painted_rows(&[0xff, b'\r', b'\n'], 1).is_empty(), "bytes that are not letters are no row");
    }

    #[test]
    fn a_painting_that_is_read_in_two_reads_cut_at_any_byte_is_met_as_one_that_is_read_whole() {
        // The painting of ConPTY after a resize of a pane that is printing, in the two ways that it begins (`Console::paint`, `Console::paint_after_scrolling`), cut where a read can
        // end: after each of its bytes, in its `ESC [ H`, in the letters of its first rows and after them. A pipe gives what it holds when it is read, and that is not where a painting ends.
        for scrolled_first in [false, true] {
            for (columns, rows) in [(20, 9), (30, 12)] {
                // A console says the line feed first only when its program has printed since it painted last.
                for count in if scrolled_first { 1..=4 } else { 0..=4 } {
                    let printed = printed_after_twenty(count);
                    let every: Vec<String> = (1..=20 + count).map(|number| format!("line {number}")).collect();
                    let length = Pane::printing(20, 6, 20).resize_and_paint_in_reads(columns, rows, &printed, scrolled_first, None);
                    let mut lost = Vec::new();
                    for cut in 1..length {
                        let mut pane = Pane::printing(20, 6, 20);
                        pane.resize_and_paint_in_reads(columns, rows, &printed, scrolled_first, Some(cut));
                        if pane.rows() != every {
                            lost.push(cut);
                        }
                    }
                    assert!(lost.is_empty(), "{columns}x{rows}, {count} lines printed before the console took its size, painting from `{}`: lines are lost when the {length} bytes are cut after byte {lost:?}", if scrolled_first { "a scroll" } else { "its first row" });
                }
            }
        }
    }

    #[test]
    fn a_painting_is_cut_where_it_ends_before_its_rows_are_known_and_is_not_where_what_is_not_known_ends_it() {
        assert!(is_cut(b""), "nothing of it yet");
        assert!(is_cut(b"one"), "a row that is not ended");
        assert!(is_cut(b"one\r\ntwo\x1b[K"), "the second row is not ended yet");
        assert!(is_cut(b"one\r\n\x1b"), "the beginning of a sequence");
        assert!(is_cut(b"one\r\n\x1b[3"), "a sequence that has no end yet");
        assert!(is_cut("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}".as_bytes().split_at(3).0), "a letter of which one byte is read");
        assert!(!is_cut(b"one\r\ntwo\x1b[K\r\nthree\x1b[K\r\nfour"), "three rows are the rows that are looked for");
        assert!(!is_cut(b"\x1b[K\r\nrest"), "a first row that is empty is no row to look for");
        assert!(!is_cut(b"one\r\n\x1b[2;3Hmoved"), "what is not known ends what can be read of it");
        assert!(!is_cut(b"one\r\n\x07"), "a control that is not known");
        assert!(!is_cut(&[0xff]), "bytes that are not letters");
    }

    #[test]
    fn what_a_read_ends_in_the_middle_of_a_painting_is_given_to_the_emulator_with_the_next_read_and_never_more_than_the_most_that_is_held() {
        let mut pane = Pane::printing(20, 6, 20);
        resize_grid(&mut pane.term, 20, 9);
        pane.feed("\x1b[?25l\x1b[Hnew");
        assert!(!row_text(&pane.term, 0).starts_with("new"), "the cut painting waits for the rest of it: {:?}", row_text(&pane.term, 0));
        // It waits for the rows that tell where it is (`WITNESSES`), and then all of it is given, in the order that it was said.
        pane.feed("\x1b[K\r\ntwo\x1b[K\r\n");
        assert!(!row_text(&pane.term, 0).starts_with("new"), "two rows are not enough to tell: {:?}", row_text(&pane.term, 0));
        pane.feed("three\x1b[K\r\nfour\x1b[K");
        assert_eq!((0..4).map(|line| row_text(&pane.term, line)).collect::<Vec<_>>(), ["new", "two", "three", "four"], "and is given with the read that has the rest");
        let mut long = Pane::printing(20, 6, 20);
        resize_grid(&mut long.term, 20, 9);
        long.feed(&format!("\x1b[?25l\x1b[H{}", "x".repeat(MOST_HELD + 1)));
        assert!(row_text(&long.term, 0).starts_with("xxxx"), "a painting that is cut after more than the most that is held is given as it comes");
    }

    #[test]
    fn what_is_read_is_given_to_the_emulator_at_once_where_the_cursor_is_shown_or_the_screen_is_a_programs() {
        // A console that paints hides its cursor and has its screen; a program that homes its cursor and writes is none of that.
        let mut shown = Pane::printing(20, 6, 20);
        resize_grid(&mut shown.term, 20, 9);
        shown.feed("\x1b[Habc");
        assert!(row_text(&shown.term, 0).starts_with("abc"), "a cursor that is shown: {:?}", row_text(&shown.term, 0));
        let mut screen_of_its_own = Pane::printing(20, 6, 20);
        resize_grid(&mut screen_of_its_own.term, 20, 9);
        screen_of_its_own.feed("\x1b[?1049h\x1b[?25l\x1b[Habc");
        assert!(row_text(&screen_of_its_own.term, 0).starts_with("abc"), "a screen of its own: {:?}", row_text(&screen_of_its_own.term, 0));
    }

    #[test]
    fn a_stream_that_says_home_and_is_cut_at_any_byte_is_read_as_it_is_whole_in_a_grid_that_was_resized_and_in_one_that_was_not() {
        // None of its rows is a row that the grid has, so nothing is mended: what the cut may change is the emulator's own reading of it, and it must not.
        let stream = "\x1b[?25l\x1b[Hone\x1b[K\r\ntwo\x1b[K\r\nthree\x1b[K\r\nfour\x1b[1;1Hfive\x1b[K\x1b[1;31m red\x1b[0m\x1b[H\x1b[1;1Hsix\x1b[K\r\nseven";
        // What a pane shows after it has read `reads` one after the other (it is resized where it is, and does not move after: a grid is known by its address).
        let read = |resized: bool, reads: &[&str]| {
            let mut pane = Pane::printing(20, 6, 20);
            if resized {
                resize_grid(&mut pane.term, 20, 9);
            }
            for text in reads {
                pane.feed(text);
            }
            (pane.rows(), pane.term.grid().cursor.point, pane.term.mode().contains(TermMode::SHOW_CURSOR))
        };
        for resized in [false, true] {
            let whole = read(resized, &[stream]);
            for cut in 1..stream.len() {
                assert_eq!(read(resized, &[&stream[..cut], &stream[cut..]]), whole, "resized: {resized}, cut after byte {cut}");
            }
        }
    }

    /// The folder of a person's project on a Russian Windows, which the shell says it is in at each prompt.
    const FOLDER: &str = "C:\\Users\\Иван\\проект";

    /// A prompt as a shell with integration says it (the folder, where the prompt begins and where it ends), and the console shows the words of it.
    fn waiting(pane: &mut Pane) {
        pane.feed(&format!("\x1b]9;9;\"{FOLDER}\"\x07\x1b]133;A\x07"));
        pane.say("PS> ");
        pane.feed("\x1b]133;B\x07");
    }

    /// A command that is typed at a prompt and run: its output begins (`OSC 133 ; C`), is `lines`, and ends with `exit` (`D`).
    fn ran(pane: &mut Pane, command: &str, lines: &[&str], exit: i32) {
        waiting(pane);
        pane.line(command);
        pane.feed("\x1b]133;C\x07");
        for line in lines {
            pane.line(line);
        }
        pane.feed(&format!("\x1b]133;D;{exit}\x07"));
    }

    /// A pane that has run two commands (the first printed letters of two bytes and lines that say the same) and waits at a prompt: fourteen rows with three marks, which a pane shorter than that
    /// has some of in its history.
    fn prompted((columns, rows): (usize, usize)) -> Pane {
        let mut pane = Pane::new(columns, rows);
        ran(&mut pane, "git log", &["Привет, мир", "ok", "ok", "ok", "Каталог: C:\\Users\\Иван", "ok", "последняя строка"], 0);
        ran(&mut pane, "dir", &["ok", "Каталог", "ok", "конец"], 1);
        waiting(&mut pane);
        pane
    }

    /// What each mark of the grid is of, the oldest first: the letters of the row that it is on, and what it says of the command typed there.
    fn prompts_of(pane: &Pane) -> Vec<String> {
        crate::marks::marks(&pane.term)
            .into_iter()
            .map(|mark| {
                let row = crate::snapshot::row_text_of(pane.term.grid(), mark.line.0);
                format!("{row} => began {:?}, ended {:?}, exit {:?}, in {:?}", mark.started, mark.ended, mark.exit, mark.cwd)
            })
            .collect()
    }

    #[test]
    fn the_prompts_of_a_screen_that_its_console_paints_again_keep_their_marks_on_the_rows_that_they_were_on() {
        // A taller pane, a shorter one, one whose first prompt is in the history and a wider one: the painting of each writes over the first cell of every row of the screen, where a mark is.
        for (before, after) in [((60, 16), (60, 22)), ((60, 16), (60, 12)), ((60, 10), (60, 13)), ((60, 16), (70, 16))] {
            let mut pane = prompted(before);
            let was = prompts_of(&pane);
            assert_eq!(was.len(), 3, "{before:?}: the three prompts are marked: {was:?}");
            assert!(was[0].starts_with("PS> git log => began Some(") && was[0].ends_with(&format!("in Some({FOLDER:?})")), "{before:?}: {was:?}");
            pane.resize(after.0, after.1);
            assert_eq!(prompts_of(&pane), was, "{before:?} to {after:?}");
        }
    }

    #[test]
    fn the_marks_are_where_they_were_wherever_a_read_ends_in_the_painting_of_the_console() {
        // Every byte of the painting is a place for a read to end at: in a letter of two bytes, in a sequence, between two rows, and in a row whose letters are those of a mark that was lifted.
        for (before, after) in [((60, 16), (60, 22)), ((60, 10), (60, 13))] {
            let length = {
                let mut pane = prompted(before);
                pane.console.resized(after.0, after.1);
                pane.console.paint().len()
            };
            let mut lost = Vec::new();
            for cut in 1..length {
                let mut pane = prompted(before);
                let was = prompts_of(&pane);
                resize_grid(&mut pane.term, after.0, after.1);
                pane.console.resized(after.0, after.1);
                let painting = pane.console.paint();
                for read in [&painting.as_bytes()[..cut], &painting.as_bytes()[cut..]] {
                    crate::osc::advance(&mut pane.parser, &mut pane.term, &mut pane.taps, None, read);
                }
                if prompts_of(&pane) != was {
                    lost.push(cut);
                }
            }
            assert!(lost.is_empty(), "{before:?} to {after:?}: the marks are not where they were when the painting is cut after byte {lost:?} of {length}");
        }
    }

    #[test]
    fn a_command_that_runs_while_the_console_paints_its_screen_again_ends_with_the_moment_that_it_began() {
        // What says that a command is over (`osc::Finished`) says when it began only where the mark of its prompt is in the rows: from there the pane is told that it ended, and a Thread that ran in it.
        for (before, after) in [((60, 12), (60, 16)), ((60, 12), (60, 5)), ((60, 6), (60, 9))] {
            let mut pane = Pane::new(before.0, before.1);
            ran(&mut pane, "dir", &["ok"], 0);
            waiting(&mut pane);
            pane.line("make");
            pane.feed("\x1b]133;C\x07");
            let began = crate::marks::marks(&pane.term).last().and_then(|mark| mark.started).expect("the shell said that the command began");
            pane.line("compiling");
            pane.line("Привет, мир");
            pane.resize(after.0, after.1);
            pane.line("linking");
            pane.feed("\x1b]133;D;0\x07");
            let done = pane.taps.finished.last().copied().expect("the shell said that the command was over");
            assert_eq!((done.exit, done.started), (Some(0), Some(began)), "{before:?} to {after:?}");
        }
    }

    #[test]
    fn prompts_that_say_the_same_words_keep_each_the_mark_of_its_own_command_when_the_screen_is_painted_again() {
        for (before, after) in [((60, 12), (60, 16)), ((60, 12), (60, 8)), ((60, 12), (70, 12))] {
            let mut pane = Pane::new(before.0, before.1);
            for _ in 0..3 {
                ran(&mut pane, "dir", &["ok", "ok"], 0);
            }
            waiting(&mut pane);
            let was = prompts_of(&pane);
            assert_eq!(was.len(), 4, "{before:?}: {was:?}");
            let moments: std::collections::HashSet<&String> = was.iter().collect();
            assert_eq!(moments.len(), 4, "{before:?}: the three runs of one command began at three moments, which tell them apart: {was:?}");
            pane.resize(after.0, after.1);
            assert_eq!(prompts_of(&pane), was, "{before:?} to {after:?}");
        }
    }

    #[test]
    fn a_row_that_the_console_paints_with_other_words_is_given_no_mark_and_the_others_are() {
        let mut pane = prompted((60, 16));
        let was = prompts_of(&pane);
        resize_grid(&mut pane.term, 60, 20);
        pane.console.resized(60, 20);
        let painting = pane.console.paint().replacen("PS> dir", "PS> dir!", 1);
        assert!(painting.contains("PS> dir!"), "the console paints the prompt of the second command with a word more");
        pane.feed(&painting);
        let kept: Vec<String> = was.iter().filter(|prompt| !prompt.starts_with("PS> dir =>")).cloned().collect();
        assert_eq!(kept.len(), 2, "{was:?}");
        assert_eq!(prompts_of(&pane), kept, "the row of other words is no prompt that was there, and the rows of the same words are");
    }

    #[test]
    fn a_program_that_takes_a_screen_of_its_own_while_the_console_paints_is_given_no_mark_on_it() {
        let mut pane = prompted((60, 16));
        let second = crate::marks::marks(&pane.term)[1].line.0;
        resize_grid(&mut pane.term, 60, 20);
        pane.console.resized(60, 20);
        let painting = pane.console.paint();
        // The painting is cut before the row of the second prompt, and what comes next is a program on a screen of its own that writes the words of that row on the same row of it.
        let (first, _) = painting.split_at(painting.find("PS> dir").expect("a row of the painting"));
        pane.feed(first);
        pane.feed(&format!("\x1b[?1049h\x1b[{};1HPS> dir\x1b[K", second + 1));
        assert!(pane.term.mode().contains(TermMode::ALT_SCREEN), "the program has a screen of its own");
        assert!(crate::marks::marks(&pane.term).is_empty(), "a screen of a program has no prompts, whatever words it writes where one was");
    }
}
