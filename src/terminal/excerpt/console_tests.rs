//! What a quote and the end of a command go back to on a pane of Windows, through what its console does to the rows. A console that is given another size paints its screen again from the first row
//! (`os_pty`), which writes over the first cell of every row, and that cell is where the mark of a prompt is (`marks`). A quote goes back to its lines by the run that the marks say they are of, and
//! the end of a command says when it began by the mark of its prompt, so what a repainting does to the marks is what it does to every quote of the screen and to the end of every command that was running.
//! The same pane is also cleared, with its history or into it, runs out of room for its history, and is shown to a window that was cut off from its server (`Sink::restore`): a quote is where its own
//! rows are, or gone, and never at the rows of another run that says the same words.
//! The server is a model of the pane (its emulator, its parser and its taps, `snapshot::snapshot` for the picture) and is given the bytes of a PowerShell that says its prompts with marks, in a folder
//! with Cyrillic in its name, in reads of every size; the window is the real `Sink`. No pane, window or console runs.

use super::*;
use crate::osc::{self, Taps};
use crate::term_stream_replay_tests::{FOLDER, prompt};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use futures::channel::mpsc::UnboundedReceiver;

struct Quiet;
impl EventListener for Quiet {}

/// When the output of each command began, by the clock that the server and the window both hear it by.
const FIRST: u64 = 1_700_000_001_000;
const SECOND: u64 = 1_700_000_005_000;
const THIRD: u64 = 1_700_000_009_000;

/// What the first command printed: letters of two bytes, three lines in a row that say the same, one of them said again after a line between, and a line with a folder in it.
const FIRST_LINES: [&str; 7] = ["Привет, мир", "ok", "ok", "ok", "Каталог: C:\\Users\\Иван", "ok", "последняя строка"];

/// What the second printed: the same words as lines of the first, in other places.
const SECOND_LINES: [&str; 4] = ["ok", "Каталог", "ok", "конец"];

/// The pane as the session server holds it: the emulator, the parser that feeds it and the taps that keep what a read ended in the middle of. It is boxed because a grid is known by its address while it
/// waits for the painting of its console (`os_pty::resize_grid`).
struct Server {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

impl Server {
    fn new(cols: usize, rows: usize, history: usize) -> Box<Server> {
        let term = Term::new(osc::emulator(history, Osc52::OnlyCopy), &GridSize { cols, rows }, Quiet);
        Box::new(Server { term, parser: Processor::new(), taps: Taps::default() })
    }

    fn hear(&mut self, at: u64, bytes: &[u8]) {
        self.taps.now = Some(at);
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, bytes);
    }

    /// The pane is given another size as the server gives it on Windows (`os_pty::resize_grid`), and what the console says of it is given back: it hides its cursor, paints the rows that its screen has from
    /// the first, each cleared to its end, and shows the cursor where it is. A console has no history and keeps no marks: what it paints is letters.
    fn resize(&mut self, cols: usize, rows: usize) -> Vec<u8> {
        let was = self.term.columns();
        crate::os_pty::resize_grid(&mut self.term, cols, rows);
        crate::marks::resized(&mut self.term, was);
        let grid = self.term.grid();
        let mut painting = String::from("\x1b[?25l\x1b[H");
        for line in 0..rows as i32 {
            if line > 0 {
                painting.push_str("\r\n");
            }
            painting.push_str(&crate::snapshot::row_text_of(grid, line));
            painting.push_str("\x1b[K");
        }
        let cursor = grid.cursor.point;
        painting.push_str(&format!("\x1b[{};{}H\x1b[?25h", cursor.line.0 + 1, cursor.column.0 + 1));
        painting.into_bytes()
    }

    /// What a window that asks for the pane is sent (`Server::attach`): its size, the picture, and after it what the terminal is in the middle of.
    fn attach(&mut self) -> (u16, u16, Vec<u8>, Vec<u8>) {
        let picture = crate::snapshot::snapshot(&mut self.term, None);
        let after = self.taps.pending_for(&self.parser);
        (self.term.columns() as u16, self.term.screen_lines() as u16, picture, after)
    }
}

/// The window's side of the pane: the real sink and its terminal, and what the sink tells the window.
struct Window {
    sink: Arc<Sink>,
    term: Arc<FairMutex<Term<Proxy>>>,
    heard: UnboundedReceiver<Incoming>,
}

impl Window {
    fn new(cols: usize, rows: usize, history: usize) -> Window {
        let (tx, heard) = unbounded();
        let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
        let term = Arc::new(FairMutex::new(Term::new(osc::emulator(history, Osc52::OnlyCopy), &GridSize { cols, rows }, proxy.clone())));
        let sink = Sink::new(term.clone(), proxy);
        sink.keeps(history);
        Window { sink, term, heard }
    }

    fn hear(&self, at: Option<u64>, bytes: &[u8]) {
        self.sink.hear_clock_for_test(at);
        self.sink.feed(bytes);
    }

    /// The picture of the server comes (`Reply::Screen`), and the bytes after it (`Reply::Output`).
    fn is_sent(&self, picture: &(u16, u16, Vec<u8>, Vec<u8>)) {
        self.sink.restore_for_test(picture.0, picture.1, &picture.2);
        self.hear(None, &picture.3);
    }

    /// The pane is given another size, as the window does it on Windows (`Terminal::set_size`).
    fn resize(&self, cols: usize, rows: usize) {
        let mut term = self.term.lock();
        let was = term.columns();
        crate::os_pty::resize_grid(&mut term, cols, rows);
        crate::marks::resized(&mut term, was);
        drop(term);
        self.sink.found.changed();
    }

    /// The commands that the pane was told were over, the oldest first (`Sink::feed`).
    fn finished(&mut self) -> Vec<crate::osc::Finished> {
        std::iter::from_fn(|| self.heard.try_recv().ok())
            .filter_map(|event| match event {
                Incoming::CommandDone(done) => Some(done),
                _ => None,
            })
            .collect()
    }

    /// What was typed for the run that began at one of `stamps`, where the rows hold it.
    fn command_of(&self, stamps: &[u64]) -> Option<String> {
        let term = self.term.lock();
        let blocks = Blocks::of(&*term);
        stamps.iter().find_map(|stamp| blocks.started_at(*stamp)).map(|block| block.command_text(&*term))
    }

    /// The first row of line `nth` (from 0) of what the run that began at one of `stamps` printed.
    fn row_of(&self, stamps: &[u64], nth: usize) -> i32 {
        let term = self.term.lock();
        let blocks = Blocks::of(&*term);
        let block = stamps.iter().find_map(|stamp| blocks.started_at(*stamp)).expect("the rows hold the run");
        rows_of(term.grid(), block.output_range.expect("it printed something"), nth, 1).expect("the line is there").0.0
    }

    /// Lines `first` to `last` (from 0) of what the run that began at one of `stamps` printed, selected whole and quoted at `at`.
    fn quote(&self, stamps: &[u64], first: usize, last: usize, at: u64) -> Capture {
        let mut term = self.term.lock();
        let blocks = Blocks::of(&*term);
        let block = stamps.iter().find_map(|stamp| blocks.started_at(*stamp)).expect("the rows hold the run");
        let span = block.output_range.expect("it printed something");
        let top = rows_of(term.grid(), span, first, 1).expect("the first line is there").0;
        let bottom = rows_of(term.grid(), span, last, 1).expect("the last line is there").1;
        select_lines(&mut *term, top.0, bottom.0);
        capture_in(&*term, &blocks, 7, None, at).expect("a quote")
    }

    /// Where the quote stands in the pane now, as the press on it asks (`Terminal::excerpt_standing`).
    fn standing(&self, capture: &Capture) -> Standing {
        let term = self.term.lock();
        let blocks = Blocks::of(&*term);
        standing_by(&*term, &blocks, &capture.record, &capture.text, apart_for(capture.record.at, self.sink.restored_at()))
    }

    /// The press on the quote finds its lines at the rows that the `nth` line of the run that began at one of `stamps` is on.
    fn assert_here(&self, capture: &Capture, stamps: &[u64], nth: usize, what: &str) {
        let standing = self.standing(capture);
        let Standing::Here { top, bottom } = standing else { panic!("{what}: the quote does not stand in the rows: {standing:?}") };
        assert_eq!(top, self.row_of(stamps, nth), "{what}: the first of its lines");
        assert!(bottom >= top, "{what}");
    }
}

/// The shell and its console, heard by the server and by the window while the line between them is up.
struct Machine {
    server: Box<Server>,
    window: Window,
    connected: bool,
}

impl Machine {
    fn new(cols: usize, rows: usize, history: usize) -> Machine {
        Machine { server: Server::new(cols, rows, history), window: Window::new(cols, rows, history), connected: true }
    }

    /// The shell or the console says `bytes` at `at`, in reads of `read` bytes at most: the server hears them, and the window while the line is up.
    fn say(&mut self, at: u64, bytes: &[u8], read: usize) {
        for piece in bytes.chunks(read) {
            self.server.hear(at, piece);
            if self.connected {
                self.window.hear(Some(at), piece);
            }
        }
    }

    /// A prompt as PowerShell says it in a folder that has Cyrillic and a blank in its name, with the marks of its beginning and its end.
    fn prompt(&mut self, at: u64, read: usize) {
        self.say(at, prompt(FOLDER).as_bytes(), read);
    }

    /// The prompt, and the command typed at it: the output of the command begins at `at`.
    fn begin(&mut self, at: u64, command: &str, read: usize) {
        self.prompt(at - 500, read);
        self.say(at - 400, format!("{command}\r\n").as_bytes(), read);
        self.say(at, b"\x1b]133;C\x07", read);
    }

    fn print(&mut self, at: u64, lines: &[&str], read: usize) {
        for line in lines {
            self.say(at, format!("{line}\r\n").as_bytes(), read);
        }
    }

    fn end(&mut self, at: u64, exit: i32, read: usize) {
        self.say(at, format!("\x1b]133;D;{exit}\x07").as_bytes(), read);
    }

    /// A whole run that began at `at` and ended 50 ms after: the moment that is the run's own, which tells it from every other run of the command.
    fn run(&mut self, at: u64, command: &str, lines: &[&str], exit: i32, read: usize) -> u64 {
        self.begin(at, command, read);
        self.print(at, lines, read);
        self.end(at + 50, exit, read);
        at
    }

    /// The pane is given another size, the server's grid and the window's while the line is up, and what its console says of it is given back.
    fn resize(&mut self, cols: usize, rows: usize) -> Vec<u8> {
        if self.connected {
            self.window.resize(cols, rows);
        }
        self.server.resize(cols, rows)
    }

    /// The line breaks: what is said now the window does not hear.
    fn cut(&mut self) {
        self.connected = false;
    }

    /// The line is mended: the window asks for the pane and is sent the picture of it.
    fn mend(&mut self) {
        let picture = self.server.attach();
        self.window.is_sent(&picture);
        self.connected = true;
    }
}

/// A pane that has run two commands, the second of which failed, and waits at a prompt: the runs and the moments that they began at.
fn two_runs((cols, rows): (usize, usize), history: usize, read: usize) -> (Machine, u64, u64) {
    let mut machine = Machine::new(cols, rows, history);
    let first = machine.run(FIRST, "git log", &FIRST_LINES, 0, read);
    let second = machine.run(SECOND, "dir", &SECOND_LINES, 1, read);
    machine.prompt(SECOND + 100, read);
    (machine, first, second)
}

/// A quote of one line of a run, and what it is of: the moment that the run began at, the number of the line among what it printed (from 0), and the words of the line.
struct Quoted {
    capture: Capture,
    began: u64,
    nth: usize,
}

/// The lines of the first run that are quoted: the first of the three lines in a row that say `ok`, the one between two others, the line with a folder in it and the last.
const OF_THE_FIRST: [usize; 5] = [0, 1, 2, 4, 6];
/// And those of the second: the line that says what three lines of the first do, and the last.
const OF_THE_SECOND: [usize; 3] = [0, 2, 3];

/// Quotes of lines of runs of the window's pane, selected whole as a person selects them. `words` says the line that each is of, in the order of the lines of the run.
fn quoted(window: &Window, began: u64, lines: &[usize], words: &[&str]) -> Vec<Quoted> {
    let at = now_ms();
    lines
        .iter()
        .map(|&nth| {
            let capture = window.quote(&[began], nth, nth, at);
            assert_eq!(capture.text.trim(), words[nth], "the words that were selected");
            Quoted { capture, began, nth }
        })
        .collect()
}

/// The quotes of the two runs of `two_runs`.
fn both_runs_quoted(machine: &Machine, first: u64, second: u64) -> Vec<Quoted> {
    let mut quotes = quoted(&machine.window, first, &OF_THE_FIRST, &FIRST_LINES);
    quotes.extend(quoted(&machine.window, second, &OF_THE_SECOND, &SECOND_LINES));
    quotes
}

/// Each quote stands in the window at the rows of the line of its own run.
fn assert_stand(window: &Window, quotes: &[Quoted], what: &str) {
    for one in quotes {
        window.assert_here(&one.capture, &[one.began], one.nth, &format!("{what}: line {} of the run that began at {}", one.nth, one.began));
    }
}

#[test]
fn the_quotes_of_a_pane_stand_where_their_rows_are_when_its_console_paints_the_screen_again_wherever_a_read_ends_and_after_a_picture() {
    // A taller pane, one whose first rows are in the history, a shorter one and a wider one: the painting of each writes over the first cell of every row of the screen, where the marks of the prompts are.
    for (before, after) in [((60, 16), (60, 22)), ((60, 10), (60, 13)), ((60, 16), (60, 12)), ((60, 16), (70, 16))] {
        let length = {
            let (mut sample, ..) = two_runs(before, 200, 64);
            sample.resize(after.0, after.1).len()
        };
        for cut in (0..=length).step_by(5) {
            let (mut machine, first, second) = two_runs(before, 200, 64);
            let quotes = both_runs_quoted(&machine, first, second);
            assert_stand(&machine.window, &quotes, "before");
            let painting = machine.resize(after.0, after.1);
            machine.say(THIRD, &painting[..cut], usize::MAX);
            machine.say(THIRD, &painting[cut..], usize::MAX);
            let what = format!("{before:?} to {after:?}, the painting cut after byte {cut} of {length}");
            assert_stand(&machine.window, &quotes, &what);
            assert_eq!(machine.window.command_of(&[first]).as_deref(), Some("git log"), "{what}");
            assert_eq!(machine.window.command_of(&[second]).as_deref(), Some("dir"), "{what}");
            machine.cut();
            machine.mend();
            assert_stand(&machine.window, &quotes, &format!("{what}, after a picture"));
        }
    }
}

#[test]
fn a_window_that_was_cut_off_while_the_console_painted_is_sent_the_marks_that_the_server_kept() {
    for (before, after) in [((60, 16), (60, 22)), ((60, 10), (60, 13)), ((60, 16), (60, 12))] {
        let (mut machine, first, second) = two_runs(before, 200, 64);
        let quotes = both_runs_quoted(&machine, first, second);
        machine.cut();
        let painting = machine.resize(after.0, after.1);
        machine.say(THIRD, &painting, usize::MAX);
        machine.mend();
        let what = format!("{before:?} to {after:?}");
        assert_stand(&machine.window, &quotes, &what);
        assert_eq!(machine.window.command_of(&[second]).as_deref(), Some("dir"), "{what}");
    }
}

#[test]
fn a_quote_is_where_its_rows_are_or_gone_after_a_clear_and_after_a_picture_and_never_at_a_run_that_says_the_same() {
    let later: String = (1..=260).map(|number| format!("later line {number}\r\n")).collect();
    // What the console says between the second command and the third, and whether the rows of the first two are in the history after it: the screen is erased with its history (`CSI 3 J` after it
    // went into the history), it is cleared into the history, and later lines push the older ones out of a history that has no more room.
    for (name, between, rows_are_kept) in [
        ("erased with its history", "\x1b[H\x1b[2J\x1b[3J".to_string(), false),
        ("cleared into the history", "\x1b[2J\x1b[H".to_string(), true),
        ("pushed out of the history by later lines", later, false),
    ] {
        for mended in [false, true] {
            let (mut machine, first, second) = two_runs((60, 12), 200, 64);
            let old = both_runs_quoted(&machine, first, second);
            machine.say(THIRD - 900, between.as_bytes(), 64);
            // The same command with the same lines begins later, on the rows that the screen has now: whatever says the words of the quote, the run is another.
            let third = machine.run(THIRD, "git log", &FIRST_LINES, 0, 64);
            machine.prompt(THIRD + 100, 64);
            let new = quoted(&machine.window, third, &OF_THE_FIRST, &FIRST_LINES);
            if mended {
                machine.cut();
                machine.mend();
            }
            let what = format!("{name}{}", if mended { ", after a picture" } else { "" });
            for one in &old {
                if rows_are_kept {
                    machine.window.assert_here(&one.capture, &[one.began], one.nth, &format!("{what}: line {} of the run that began at {}", one.nth, one.began));
                } else {
                    let standing = machine.window.standing(&one.capture);
                    assert_eq!(standing, Standing::Gone, "{what}: line {} of the run that began at {}", one.nth, one.began);
                }
            }
            assert_stand(&machine.window, &new, &what);
            assert_eq!(machine.window.command_of(&[third]).as_deref(), Some("git log"), "{what}");
            assert_eq!(machine.window.command_of(&[first, second]).is_some(), rows_are_kept, "{what}: the rows of the older runs");
            if rows_are_kept {
                assert_ne!(machine.window.row_of(&[first], 1), machine.window.row_of(&[third], 1), "{what}: the two runs are on other rows");
            }
        }
    }
}

#[test]
fn the_end_of_a_command_that_ran_through_a_repainting_and_a_picture_says_when_the_command_began() {
    // What says that a command is over (`osc::Finished`) says when it began where the mark of its prompt is in the rows: from there the pane is told that it ended, and a Thread that ran in it.
    for (before, after) in [((60, 12), (60, 16)), ((60, 12), (60, 8)), ((60, 8), (60, 5))] {
        for cut_off in [false, true] {
            let mut machine = Machine::new(before.0, before.1, 200);
            machine.run(FIRST, "dir", &["ok", "ok"], 0, 64);
            machine.begin(SECOND, "make", 64);
            machine.print(SECOND, &["compiling", "Привет, мир"], 64);
            if cut_off {
                machine.cut();
            }
            let painting = machine.resize(after.0, after.1);
            machine.say(SECOND + 10, &painting, usize::MAX);
            if cut_off {
                machine.mend();
            }
            machine.print(SECOND + 20, &["linking"], 64);
            machine.end(SECOND + 60_000, 0, 64);
            let done = crate::osc::Finished { exit: Some(0), started: Some(SECOND), ended: SECOND + 60_000 };
            let what = format!("{before:?} to {after:?}, the window cut off: {cut_off}");
            assert_eq!(machine.server.taps.finished.last().copied(), Some(done), "the server: {what}");
            assert_eq!(machine.window.finished().last().copied(), Some(done), "the window: {what}");
        }
    }
}
