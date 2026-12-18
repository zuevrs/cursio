//! What a window is sent when it is shown a pane while a read has cut the painting that a console of Windows makes of its screen after a resize. `os_pty::advance` keeps the cut painting, from the
//! `ESC [ H` on, and gives it to the emulator with the next read: the terminal has not had it, so the picture of the terminal has none of it, and what is pending after the picture
//! (`Taps::pending`) has to be all that was kept, the rows that are whole in it too and not only the sequence that the read ended in. A window that lacks them draws the rows that come after the cut where
//! its cursor is (`> line 16`, and the rows after it on top of what was there), and the server, which has them, shows the screen that its console painted. A window is held to the server cell for cell,
//! with the painting cut at every byte, for a window that was given the other size by the same resize (its own grid is looked at for the painting) and for one that was shown the pane without that.

use crate::os_pty;
use crate::osc::{self, Taps};
use crate::snapshot;
use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

/// The size of the pane before the resize and after it.
const OLD: (usize, usize) = (20, 6);
const NEW: (usize, usize) = (24, 8);

#[derive(Clone)]
struct Quiet;

impl EventListener for Quiet {
    fn send_event(&self, _: PtyEvent) {}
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

/// A terminal that is given what a program printed, as a pane's and a window's are: the emulator, its parser and the taps that hold back the end of a read. It is boxed because a grid is
/// known by its address while it waits for the painting of its console (`os_pty::resize_grid`).
struct Terminal {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

impl Terminal {
    fn new((columns, rows): (usize, usize)) -> Box<Terminal> {
        Box::new(Terminal { term: Term::new(osc::emulator(100, Osc52::OnlyCopy), &Size(columns, rows), Quiet), parser: Processor::new(), taps: Taps::default() })
    }

    fn feed(&mut self, bytes: &[u8]) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, bytes);
    }

    /// What a window does with the picture of a pane (`Sink::restore`): a parser and taps that are new, and the picture given to the parser.
    fn is_shown(&mut self, picture: &[u8]) {
        self.parser = Processor::new();
        self.taps = Taps::default();
        self.parser.advance(&mut self.term, picture);
    }

    /// Everything that the terminal shows and that what comes after a picture can change: each cell of the history and of the screen, the pen, the cursor and the modes.
    fn state(&self) -> String {
        let grid = self.term.grid();
        let mut out = String::new();
        for line in grid.topmost_line().0..=grid.bottommost_line().0 {
            for column in 0..grid.columns() {
                let cell = &grid[Line(line)][Column(column)];
                out.push_str(&format!("{:?} {:?} {:?} {:?} {:?};", cell.c, cell.fg, cell.bg, cell.flags, cell.zerowidth()));
            }
            out.push('\n');
        }
        let pen = &grid.cursor.template;
        out.push_str(&format!("{:?} {:?} {:?} {:?} {:?}", grid.cursor.point, pen.fg, pen.bg, pen.flags, self.term.mode()));
        out
    }

    /// The text of every row, from the oldest line of the history to the last row of the screen, without the blanks at the end of each.
    fn rows(&self) -> Vec<String> {
        let grid = self.term.grid();
        (grid.topmost_line().0..=grid.bottommost_line().0).map(|line| snapshot::row_text_of(grid, line).trim_end().to_string()).collect()
    }
}

/// What the program of the pane printed before the resize: a line with letters of two bytes among them, so that a read can end in the middle of one, and a prompt.
const PRINTED: [&str; 20] = [
    "line 1", "line 2", "line 3", "line 4", "line 5", "line 6", "line 7", "line 8", "line 9", "line 10", "line 11", "line 12", "line 13", "line 14", "line 15", "line 16", "line 17",
    "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{43c}\u{438}\u{440}", "line 19", "line 20",
];

/// A pane of the size it had, at a prompt, whose grid was then given the new size, as the server does when a window says it (`resize`).
fn resized_pane() -> Box<Terminal> {
    let mut pane = Terminal::new(OLD);
    for line in PRINTED {
        pane.feed(format!("{line}\r\n").as_bytes());
    }
    pane.feed(b"> ");
    os_pty::resize_grid(&mut pane.term, NEW.0, NEW.1);
    pane
}

/// What the console says after the resize (measured in `os_conpty/resize_loss_tests.rs`): it hides the cursor, goes to the first row and paints the rows it has from there, each cleared to its end,
/// the six that it had (the last of the lines and the prompt) and the two that the new size has below them, and then it puts the cursor on the prompt and shows it.
fn painting() -> Vec<u8> {
    let mut rows: Vec<&str> = PRINTED[PRINTED.len() - 5..].to_vec();
    rows.push("> ");
    rows.extend(["", ""]);
    let mut bytes = String::from("\x1b[?25l\x1b[H");
    for (at, row) in rows.iter().enumerate() {
        if at > 0 {
            bytes.push_str("\r\n");
        }
        bytes.push_str(row);
        bytes.push_str("\x1b[K");
    }
    bytes.push_str("\x1b[6;3H\x1b[?25h");
    bytes.into_bytes()
}

/// Where the painting begins: the `ESC` of its `ESC [ H`.
fn home_of(painting: &[u8]) -> usize {
    painting.windows(3).position(|bytes| bytes == b"\x1b[H").expect("the painting goes to the first row")
}

/// What the server and a window show when the console's painting was read in two reads, the first of `cut` bytes, and a window was shown the pane between them: the window's terminal and the
/// server's, and what was sent after the picture. `sent` is what the window is given after the picture, given the bytes that are pending (what the server sends: none) or other bytes.
fn after_cut(cut: usize, window_asked_the_size: bool, sent: Option<&[u8]>) -> (Box<Terminal>, Box<Terminal>, Vec<u8>) {
    let painting = painting();
    let mut server = resized_pane();
    server.feed(&painting[..cut]);
    // The window is shown the pane now: the picture of the terminal, and what is pending after it.
    let picture = snapshot::snapshot(&mut server.term, None);
    let pending = server.taps.pending();
    let mut window = Terminal::new(OLD);
    if window_asked_the_size {
        os_pty::resize_grid(&mut window.term, NEW.0, NEW.1);
    } else {
        window = Terminal::new(NEW);
    }
    window.is_shown(&picture);
    window.feed(sent.unwrap_or(&pending));
    // The console goes on, and both are given the rest of what it paints.
    server.feed(&painting[cut..]);
    window.feed(&painting[cut..]);
    (window, server, pending)
}

#[test]
fn what_the_console_paints_is_the_screen_that_the_server_shows_when_its_painting_is_read_whole() {
    let painting = painting();
    let mut server = resized_pane();
    server.feed(&painting);
    let rows = server.rows();
    // The rows are where the console painted them, the lines before them in the history, none lost and none twice.
    let want: Vec<String> = PRINTED.iter().map(|line| line.to_string()).chain([">".to_string(), String::new(), String::new()]).collect();
    assert_eq!(rows[rows.len() - 8..], want[want.len() - 8..], "{rows:?}");
    assert_eq!(rows.iter().filter(|row| row.as_str() == "line 16").count(), 1, "{rows:?}");
}

#[test]
fn the_bytes_that_are_pending_while_a_painting_is_cut_are_the_painting_from_its_first_row_on() {
    let painting = painting();
    let home = home_of(&painting);
    // The console's first three rows are what tells where its painting is (`os_pty::advance`): until the third of them has its line feed, what has come is kept.
    let third_row_ends = painting.iter().enumerate().filter_map(|(at, &byte)| (byte == b'\n').then_some(at)).nth(2).expect("a third row");
    for cut in home + 1..=third_row_ends {
        let (_, _, pending) = after_cut(cut, false, None);
        assert_eq!(pending, &painting[home..cut], "cut at {cut}: from the `ESC` of `ESC [ H` ({home}) to the end of what was read");
    }
    // After the first byte of a letter of the third row: the rows that were kept and that byte, in the order they were read (the byte is the first of a letter, and no part of the kept painting).
    let third_row = painting.windows(2).position(|bytes| bytes == [0xD0, 0x9F]).expect("the third row has letters of two bytes");
    let (_, _, pending) = after_cut(third_row + 1, false, None);
    assert_eq!(pending, &painting[home..third_row + 1]);
    assert_eq!(pending.last(), Some(&0xD0));
}

#[test]
fn a_window_that_is_shown_the_pane_in_the_middle_of_a_painting_ends_where_the_server_does_with_the_painting_cut_at_any_byte() {
    let len = painting().len();
    let (mut cuts, mut held, mut broken_without_it) = (0, 0, 0);
    for asked in [false, true] {
        for cut in 0..=len {
            let (window, server, pending) = after_cut(cut, asked, None);
            let (got, want) = (window.state(), server.state());
            assert!(got == want, "painting cut at {cut} of {len} bytes, window asked the size {asked}, pending {pending:?}:\nwindow {:?}\nserver {:?}", window.rows(), server.rows());
            cuts += 1;
            if pending.len() > 3 {
                held += 1;
                // The test can tell: what is not sent is missed by the windows that are shown the pane while the painting is kept.
                let (window, server, _) = after_cut(cut, asked, Some(&[]));
                if window.state() != server.state() {
                    broken_without_it += 1;
                }
            }
        }
    }
    assert_eq!(cuts, 2 * (len + 1));
    assert!(held >= 40, "{held} cuts with a painting that is kept of {cuts}");
    assert!(broken_without_it >= 30, "{broken_without_it} of them are drawn otherwise when the bytes that are pending are not sent");
}
