//! Where the prompts are, for a shell that says so.
//!
//! A shell with integration marks where its prompt began with `ESC ] 133 ; A` and where it ends with `ESC ] 133 ; B` (see
//! `osc::Taps`). The emulator underneath ignores both, and has no place to keep a position that goes on pointing at the
//! same text when the text scrolls out of sight, is cut off the end of the history, is reflowed to another width, or is
//! sent again to a window that has just come. So the mark is put into the text itself: the first cell of the row a prompt
//! ends on carries a hyperlink of a made-up kind (`cursio-mark:prompt`, which `links` does not open), whose id says how many
//! rows above that the prompt began. A cell goes where its text goes, and the server's picture of the screen, which is what
//! a window is sent, replays it as the hyperlink it is.
//!
//! What it does not survive: a program drawing over that cell (a prompt that is redrawn says where it is again, but a row
//! that was erased is no longer a prompt), and the rows of a screen that was cleared.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions as _, Grid, Scroll};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell, Flags, Hyperlink};
use alacritty_terminal::term::{Term, TermMode};

/// What the mark is, as a link. It is not one `links::allowed` would open.
const URI: &str = "cursio-mark:prompt";

/// A prompt that the shell said it drew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    /// The row the prompt ends on, where the command is typed.
    pub line: Line,
    /// How many rows above that it began (a prompt of two lines: one).
    pub up: u16,
}

impl Mark {
    /// The row the prompt began on.
    pub fn start(self) -> Line {
        Line(self.line.0 - i32::from(self.up))
    }
}

/// Marks the row the cursor is on as the end of a prompt that began `up` rows above. A program that has a screen of its
/// own (the alternate one) has no prompt.
pub fn tag<T: EventListener>(term: &mut Term<T>, up: u16) {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return;
    }
    let grid = term.grid_mut();
    let line = grid.cursor.point.line;
    grid[line][Column(0)].set_hyperlink(Some(Hyperlink::new(Some(format!("up{up}")), URI.to_string())));
}

/// The prompts there are in the history and on the screen, the oldest first. A scan of the rows, which a key press can
/// afford and a frame cannot.
pub fn marks<T: EventListener>(term: &Term<T>) -> Vec<Mark> {
    let grid = term.grid();
    let mut found = Vec::new();
    for line in grid.topmost_line().0..=grid.bottommost_line().0 {
        if let Some(link) = grid[Line(line)][Column(0)].hyperlink()
            && link.uri() == URI
        {
            let up = link.id().strip_prefix("up").and_then(|up| up.parse().ok()).unwrap_or(0);
            found.push(Mark { line: Line(line), up });
        }
    }
    found
}

fn wraps(grid: &Grid<Cell>, line: Line) -> bool {
    grid[line][grid.last_column()].flags.contains(Flags::WRAPLINE)
}

fn blank(grid: &Grid<Cell>, line: Line) -> bool {
    (0..grid.columns()).all(|column| matches!(grid[line][Column(column)].c, ' ' | '\0'))
}

/// The first and the last row of what the last command that gave any output printed, when the shell has said where
/// its prompts were. The command was typed at one prompt (and may have wrapped over more rows than that one), and
/// the output ends where the next prompt began, less the blank rows that end it. A prompt that was answered with
/// nothing but Return has no output, and the one before it is looked at.
pub fn last_output<T: EventListener>(term: &Term<T>) -> Option<(Line, Line)> {
    let grid = term.grid();
    for pair in marks(term).windows(2).rev() {
        let (typed, next) = (pair[0], pair[1]);
        let mut first = Line(typed.line.0 + 1);
        while first < next.start() && wraps(grid, Line(first.0 - 1)) {
            first = Line(first.0 + 1);
        }
        let mut last = Line(next.start().0 - 1);
        while last >= first && blank(grid, last) {
            last = Line(last.0 - 1);
        }
        if first <= last {
            return Some((first, last));
        }
    }
    None
}

/// Where a jump to the previous or the next prompt goes from the row at the top of the view: the row the prompt began on.
/// `None` when there is none that way.
pub fn jump(found: &[Mark], top: Line, previous: bool) -> Option<Line> {
    let starts = found.iter().map(|mark| mark.start());
    if previous { starts.filter(|start| *start < top).max() } else { starts.filter(|start| *start > top).min() }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osc::{self, Taps};
    use crate::snapshot;
    use alacritty_terminal::grid::Dimensions;
    use alacritty_terminal::term::Osc52;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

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
            assert_eq!(shell.row(mark.start()), "~/proj main");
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
    fn what_the_last_command_printed_is_found_and_an_empty_return_is_skipped() {
        let mut shell = Shell::new(40, 30, 100);
        session(&mut shell);
        // The last prompt waits; the one before it was `pwd`, with `/home/me` and a blank row.
        let (first, last) = last_output(&shell.term).unwrap();
        assert_eq!((shell.row(first), shell.row(last)), ("/home/me".to_string(), "/home/me".to_string()));
        assert_eq!(first, last);

        // Before `pwd` there was a bare Return, and before that `ls`.
        let mut shell = Shell::new(40, 30, 100);
        shell.prompt("ls");
        shell.feed("a.txt\r\nb.txt\r\n");
        shell.prompt("");
        shell.prompt("");
        let (first, last) = last_output(&shell.term).unwrap();
        assert_eq!((shell.row(first), shell.row(last)), ("a.txt".to_string(), "b.txt".to_string()));

        // Nothing has been run: there is no output.
        let mut shell = Shell::new(40, 30, 100);
        shell.prompt("");
        assert_eq!(last_output(&shell.term), None);
    }

    #[test]
    fn a_command_that_wrapped_is_not_part_of_its_output() {
        let mut shell = Shell::new(20, 30, 100);
        shell.prompt(&"x".repeat(30));
        shell.feed("the output\r\n");
        shell.prompt("");
        let (first, last) = last_output(&shell.term).unwrap();
        assert_eq!((shell.row(first), shell.row(last)), ("the output".to_string(), "the output".to_string()));
    }

    #[test]
    fn a_jump_goes_to_where_the_prompt_began_from_the_top_of_the_view() {
        let found = [Mark { line: Line(3), up: 1 }, Mark { line: Line(10), up: 1 }, Mark { line: Line(20), up: 2 }];
        // The starts are 2, 9 and 18.
        assert_eq!(jump(&found, Line(18), true), Some(Line(9)));
        assert_eq!(jump(&found, Line(2), true), None);
        assert_eq!(jump(&found, Line(2), false), Some(Line(9)));
        assert_eq!(jump(&found, Line(18), false), None);
        assert_eq!(jump(&found, Line(-5), false), Some(Line(2)));
        assert_eq!(jump(&[], Line(0), true), None);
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
}
