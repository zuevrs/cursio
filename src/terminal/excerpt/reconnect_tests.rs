//! The lines of a quote, looked for again after the pane was cut off from its server and was sent the picture of it again (`Sink::restore`), where something else had changed on the way: the width of the pane or
//! of the server's, lines that the output says more than once, history that was let go of, a run that was half done at the cut, a prompt that was open, or a server of a build before the sign that a prompt has
//! begun (`Taps::pending_for`). `picture_clock_tests` has the two clocks and `light_tests` a pane that let go of its older lines; this is the same lookup with the whole of what a reconnect does to the rows.
//! The server is a model of the pane (its emulator, its parser and its taps, `snapshot::snapshot` for the picture) and the window is the real `Sink`, which puts the picture in and hears the shell after it as
//! it does. Each hears the shell by a clock of its own, a little apart. No pane, window or server runs.

use super::*;
use crate::osc::{self, Taps};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use futures::channel::mpsc::UnboundedReceiver;

const PROMPT_BEGINS: &str = "\x1b]133;A;cursio\x07";
const PROMPT_ENDS: &str = "\x1b]133;B;cursio\x07";
const OUTPUT_BEGINS: &str = "\x1b]133;C;cursio\x07";

/// A prompt that fits in any pane of these tests, and one that is longer than the narrow ones.
const SHORT: &str = "~/p % ";
const LONG: &str = "~/work/app main % ";

struct Quiet;
impl EventListener for Quiet {}

/// What a server of a build before the sign that a prompt has begun sends after its picture: what the terminal is in the middle of, and not that sign.
fn without_the_sign(mut after: Vec<u8>) -> Vec<u8> {
    if after.starts_with(b"\x1b]133;A")
        && let Some(end) = after.iter().position(|&byte| byte == 0x07)
    {
        after.drain(..=end);
    }
    after
}

/// The pane as the session server holds it: the emulator, the parser that feeds it and the taps that keep what a read ended in the middle of.
struct Server {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
    /// Whether it is a build before the sign that a prompt has begun.
    old: bool,
}

impl Server {
    fn new(cols: usize, rows: usize, history: usize, old: bool) -> Server {
        let term = Term::new(osc::emulator(history, Osc52::OnlyCopy), &GridSize { cols, rows }, Quiet);
        Server { term, parser: Processor::new(), taps: Taps::default(), old }
    }

    fn hear(&mut self, at: Option<u64>, text: &str) {
        self.taps.now = at;
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, text.as_bytes());
    }

    fn resize(&mut self, cols: usize, rows: usize) {
        let was = self.term.columns();
        self.term.resize(GridSize { cols, rows });
        crate::marks::resized(&mut self.term, was);
    }

    /// The same for a build that wrapped its rows again and left the marks where the emulator put them.
    fn resize_as_before(&mut self, cols: usize, rows: usize) {
        self.term.resize(GridSize { cols, rows });
    }

    /// What a window that asks for the pane is sent (`Server::attach`): its size, the picture, and after it what the terminal is in the middle of.
    fn attach(&mut self) -> (u16, u16, Vec<u8>, Vec<u8>) {
        let mut picture = crate::snapshot::snapshot(&mut self.term, None);
        // The picture ends with the name that the pane has got to for its runs, where it names them (`Taps::seed`; nothing for a server that names none, and then this is what it was).
        picture.extend(self.taps.seed());
        let after = self.taps.pending_for(&self.parser);
        let after = if self.old { without_the_sign(after) } else { after };
        (self.term.columns() as u16, self.term.screen_lines() as u16, picture, after)
    }
}

/// The window's side of the pane: the real sink and its terminal, and what the sink tells the window.
struct Window {
    sink: Arc<Sink>,
    term: Arc<FairMutex<Term<Proxy>>>,
    _heard: UnboundedReceiver<Incoming>,
}

impl Window {
    fn new(cols: usize, rows: usize, history: usize) -> Window {
        let (tx, heard) = unbounded();
        let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
        let term = Arc::new(FairMutex::new(Term::new(osc::emulator(history, Osc52::OnlyCopy), &GridSize { cols, rows }, proxy.clone())));
        let sink = Sink::new(term.clone(), proxy);
        sink.keeps(history);
        Window { sink, term, _heard: heard }
    }

    fn hear(&self, at: Option<u64>, text: &[u8]) {
        self.sink.hear_clock_for_test(at);
        self.sink.feed(text);
    }

    /// The picture of the server comes (`Reply::Screen`), and the bytes after it (`Reply::Output`).
    fn is_sent(&self, picture: &(u16, u16, Vec<u8>, Vec<u8>)) {
        self.sink.restore_for_test(picture.0, picture.1, &picture.2);
        self.hear(None, &picture.3);
    }

    /// The pane is given another size, as the window does when its space changes (`Terminal::set_size`).
    fn resize(&self, cols: usize, rows: usize) {
        let mut term = self.term.lock();
        let was = term.columns();
        term.resize(GridSize { cols, rows });
        crate::marks::resized(&mut term, was);
        drop(term);
        self.sink.found.changed();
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

    /// The press on the quote finds its lines `top` to `bottom`, at the rows that the `nth` line of the run that began at one of `stamps` is on.
    fn assert_here(&self, capture: &Capture, stamps: &[u64], nth: usize, what: &str) {
        let standing = self.standing(capture);
        let Standing::Here { top, bottom } = standing else { panic!("{what}: the quote does not stand in the rows: {standing:?}") };
        assert_eq!(top, self.row_of(stamps, nth), "{what}: the first of its lines");
        assert!(bottom >= top, "{what}");
    }
}

/// When a run began, by the clock of each of the two that heard it.
#[derive(Clone, Copy, Debug)]
struct Stamps {
    server: u64,
    window: u64,
}

impl Stamps {
    fn both(&self) -> [u64; 2] {
        [self.server, self.window]
    }
}

/// A shell that says where its commands are, heard by the server and by the window as long as the line between them is up.
struct World {
    server: Server,
    window: Window,
    connected: bool,
    /// How much later by the window's clock than by the server's the shell is heard.
    skew: i64,
    /// When the next command's output begins, by the server's clock.
    clock: u64,
    /// How long after a command ended the next one begins.
    pause: u64,
    prompt: String,
    /// The prompt that waits for a command is drawn: the one that follows a command is not drawn twice.
    prompted: bool,
}

impl World {
    fn new(cols: usize, rows: usize, history: usize, old: bool, skew: i64) -> World {
        World {
            server: Server::new(cols, rows, history, old),
            window: Window::new(cols, rows, history),
            connected: true,
            skew,
            clock: 10_000,
            pause: 1_000,
            prompt: SHORT.to_string(),
            prompted: false,
        }
    }

    /// The shell says `text` at `at` by the server's clock; the window hears it, by its own, while the line is up.
    fn say(&mut self, at: Option<u64>, text: &str) {
        self.server.hear(at, text);
        if self.connected {
            self.window.hear(at.map(|at| at.saturating_add_signed(self.skew)), text.as_bytes());
        }
    }

    /// The prompt, as the shell draws it where a command is to be typed.
    fn prompt(&mut self) {
        if !self.prompted {
            let text = format!("{PROMPT_BEGINS}{}{PROMPT_ENDS}", self.prompt);
            self.say(None, &text);
            self.prompted = true;
        }
    }

    /// The prompt is begun and its end is not said yet.
    fn open_prompt(&mut self) {
        let text = format!("{PROMPT_BEGINS}{}", self.prompt);
        self.say(None, &text);
    }

    fn close_prompt(&mut self) {
        self.say(None, PROMPT_ENDS);
        self.prompted = true;
    }

    /// The command is typed and run, and its output begins: the moment that each of the two heard it.
    fn begin(&mut self, command: &str) -> Stamps {
        self.prompt();
        self.say(None, &format!("{command}\r\n"));
        self.prompted = false;
        let began = self.clock;
        self.say(Some(began), OUTPUT_BEGINS);
        Stamps { server: began, window: began.saturating_add_signed(self.skew) }
    }

    fn print(&mut self, lines: &[&str]) {
        for line in lines {
            self.say(None, &format!("{line}\r\n"));
        }
    }

    fn end(&mut self, exit: i32) {
        self.say(Some(self.clock + 50), &format!("\x1b]133;D;{exit};cursio\x07"));
        self.clock += self.pause;
    }

    /// A whole run, and the prompt that follows it.
    fn run(&mut self, command: &str, output: &[&str], exit: i32) -> Stamps {
        let stamps = self.begin(command);
        self.print(output);
        self.end(exit);
        self.prompt();
        stamps
    }

    /// The command `clear` is typed and run: it says `how`, and the prompt that follows it is at the top of the screen.
    fn clear(&mut self, how: &str) {
        self.begin("clear");
        self.say(None, how);
        self.end(0);
        self.prompt();
    }

    /// The line breaks: what the shell says now the window does not hear.
    fn cut(&mut self) {
        self.connected = false;
    }

    /// The line is mended: the window asks for the pane and is sent the picture of it.
    fn mend(&mut self) {
        let picture = self.server.attach();
        self.window.is_sent(&picture);
        self.connected = true;
    }

    /// The pane is given another size, in the window and in the server.
    fn resize(&mut self, cols: usize, rows: usize) {
        self.server.resize(cols, rows);
        self.window.resize(cols, rows);
    }
}

const LINES: [&str; 5] = [
    "compiling a crate with a name that is longer than twenty cells",
    "ok",
    "warning: a second line, wider than twenty cells as well",
    "ok",
    "done",
];

/// What a shell's `clear` says: the screen goes up into the history and what the history held stays, or the history is erased as well (`ESC [ 3 J`, which the `clear` of most Linux shells adds).
const CLEAR_KEEPING_HISTORY: &str = "\x1b[H\x1b[2J";
const CLEAR_ERASING_HISTORY: &str = "\x1b[H\x1b[2J\x1b[3J";

#[test]
fn a_quote_is_found_after_the_server_and_the_window_were_given_other_widths_around_the_reconnect() {
    for (window, server) in [(40, 100), (100, 40), (40, 20), (20, 40), (30, 30)] {
        let mut world = World::new(window, 12, 400, false, 120);
        world.run("make", &LINES, 0);
        let second = world.run("make", &LINES, 0);
        world.run("make", &LINES, 0);
        let at = now_ms();
        // The first of its lines that the run says twice and the long one after it (more rows than one in a narrow pane), and the long one alone.
        let two = world.window.quote(&[second.window], 1, 2, at);
        let one = world.window.quote(&[second.window], 2, 2, at);
        world.cut();
        world.server.resize(server, 12);
        world.mend();
        world.window.resize(window, 12);
        let what = format!("pane {window}, server {server}");
        world.window.assert_here(&two, &second.both(), 1, &what);
        world.window.assert_here(&one, &second.both(), 2, &what);
        // And once more, when the line breaks again and the pane is the width that it asked for.
        world.cut();
        world.mend();
        world.window.assert_here(&two, &second.both(), 1, &what);
    }
}

#[test]
fn a_prompt_longer_than_the_pane_keeps_its_command_at_every_width() {
    for first in [100, 12] {
        let mut world = World::new(first, 12, 400, false, 0);
        world.prompt = LONG.to_string();
        let ls = world.run("ls", &["a.txt", "b.txt"], 0);
        let make = world.run("make", &["built", "ok"], 0);
        let at = now_ms();
        let quote = world.window.quote(&[ls.window], 1, 1, at);
        for width in [30, 12, 100, 20, 100, 12] {
            world.resize(width, 12);
            let what = format!("begun at {first} columns, now {width}");
            assert_eq!(world.window.command_of(&ls.both()).as_deref(), Some("ls"), "{what}");
            assert_eq!(world.window.command_of(&make.both()).as_deref(), Some("make"), "{what}");
            world.window.assert_here(&quote, &ls.both(), 1, &what);
        }
        // The picture that the server sends of rows that it wrapped again at this width.
        world.cut();
        world.mend();
        world.window.assert_here(&quote, &ls.both(), 1, "after a picture at 12 columns");
        world.window.resize(100, 12);
        world.window.assert_here(&quote, &ls.both(), 1, "after a picture at 12 columns and 100 in the window");
        assert_eq!(world.window.command_of(&make.both()).as_deref(), Some("make"));
    }
}

#[test]
fn a_picture_of_rows_that_a_server_of_an_earlier_build_wrapped_again_has_its_marks_put_back_by_the_window() {
    let mut world = World::new(12, 12, 400, true, 0);
    world.prompt = LONG.to_string();
    let ls = world.run("ls", &["a.txt", "b.txt"], 0);
    let quote = world.window.quote(&[ls.window], 0, 0, now_ms());
    world.cut();
    world.server.resize_as_before(100, 12);
    world.mend();
    world.window.assert_here(&quote, &ls.both(), 0, "the window was sent rows that were joined");
    assert_eq!(world.window.command_of(&ls.both()).as_deref(), Some("ls"));
}

#[test]
fn a_quote_of_a_line_that_the_output_says_again_is_found_in_its_own_run_and_at_its_own_place() {
    let lines = ["ok", "ok", "ok", "built", "ok", "ok"];
    for skew in [-200, 0, 120, 249] {
        let mut world = World::new(40, 12, 400, false, skew);
        world.run("make", &lines, 0);
        let second = world.run("make", &lines, 0);
        world.cut();
        let third = world.run("make", &lines, 0);
        let at = now_ms();
        let line = world.window.quote(&[second.window], 1, 1, at);
        let built = world.window.quote(&[second.window], 3, 3, at);
        let several = world.window.quote(&[second.window], 4, 5, at);
        world.mend();
        let what = format!("skew {skew}");
        // Said three times in a row, the second of them, and in the run between two that say the same.
        world.window.assert_here(&line, &second.both(), 1, &what);
        world.window.assert_here(&built, &second.both(), 3, &what);
        world.window.assert_here(&several, &second.both(), 4, &what);
        assert_ne!(world.window.row_of(&second.both(), 1), world.window.row_of(&third.both(), 1), "{what}: the runs are on other rows");
    }
}

#[test]
fn a_run_that_began_within_the_reach_of_two_clocks_of_another_is_never_taken_for_it() {
    let mut world = World::new(40, 12, 400, false, 120);
    world.pause = 100;
    let first = world.run("date", &["Sun Dec 20", "10:00:01"], 0);
    let second = world.run("date", &["Sun Dec 20", "10:00:01"], 0);
    let quote = world.window.quote(&[first.window], 1, 1, now_ms());
    world.cut();
    world.mend();
    // Two runs of one command whose moments are nearer than the clocks may be apart: the lines are in the first or are not said to be anywhere.
    match world.window.standing(&quote) {
        Standing::Gone => {}
        Standing::Here { top, .. } => assert_eq!(top, world.window.row_of(&first.both(), 1), "the other run is on row {}", world.window.row_of(&second.both(), 1)),
        other => panic!("{other:?}"),
    }
}

/// Two runs of one command that began together, a clear that erased the history, the same command run once more, and a reconnect: the one run that the picture has began near the moment of each quote by the
/// clock of the server, and is the run of neither. Neither quote is shown at it, though it is the only candidate; the quote of that run is.
#[test]
fn quotes_of_two_runs_that_began_together_are_gone_after_a_clear_and_a_reconnect_and_never_shown_at_the_one_run_that_is_left() {
    let lines = ["Sun Dec 20", "10:00:01"];
    for skew in [60, 120, 249] {
        for missed in [true, false] {
            let mut world = World::new(40, 30, 400, false, skew);
            world.pause = 100;
            let first = world.run("date", &lines, 0);
            let second = world.run("date", &lines, 0);
            let one = world.window.quote(&[first.window], 1, 1, now_ms());
            let two = world.window.quote(&[second.window], 1, 1, now_ms());
            let what = format!("skew {skew}, the clear missed by the window: {missed}");
            assert!([&one, &two].iter().all(|quote| quote.record.run.as_ref().is_some_and(|run| run.twin)), "{what}: each knows that the other began beside it");
            if missed {
                world.cut();
            }
            world.clear(CLEAR_ERASING_HISTORY);
            let third = world.run("date", &lines, 0);
            assert!([first, second].iter().all(|run| third.server.abs_diff(run.window) <= HEARD_APART_MS), "{what}: the run that is left is near enough to be taken for either");
            if !missed {
                world.cut();
            }
            world.mend();
            assert_eq!(world.window.standing(&one), Standing::Gone, "{what}: the first run");
            assert_eq!(world.window.standing(&two), Standing::Gone, "{what}: the second run");
            let new = world.window.quote(&third.both(), 1, 1, now_ms());
            world.window.assert_here(&new, &third.both(), 1, &what);
        }
    }
}

/// A quote of a run that had no twin, a clear that erased the history, and two runs of the same command a moment apart: the moment of only one of them is within the reach of the quote's, and that one is
/// not taken for the run, for it has a twin of its own. The two runs are found by their own moments.
#[test]
fn a_quote_of_a_run_that_a_clear_erased_is_gone_where_the_picture_has_two_runs_of_its_command_a_moment_apart_and_one_is_near() {
    let lines = ["Sun Dec 20", "10:00:01"];
    for skew in [-40, 0, 40] {
        for missed in [true, false] {
            let mut world = World::new(40, 30, 400, false, skew);
            world.pause = 100;
            let first = world.run("date", &lines, 0);
            let old = world.window.quote(&[first.window], 1, 1, now_ms());
            let what = format!("skew {skew}, the clear missed by the window: {missed}");
            assert!(old.record.run.as_ref().is_some_and(|run| !run.twin), "{what}: no other run of the command was near it when it was quoted");
            if missed {
                world.cut();
            }
            world.clear(CLEAR_ERASING_HISTORY);
            let near = world.run("date", &lines, 0);
            let further = world.run("date", &lines, 0);
            assert!(near.server.abs_diff(first.window) <= HEARD_APART_MS, "{what}: one is within the reach of the quote's moment");
            assert!(further.server.abs_diff(first.window) > HEARD_APART_MS, "{what}: and the other is not");
            if !missed {
                world.cut();
            }
            world.mend();
            assert_eq!(world.window.standing(&old), Standing::Gone, "{what}");
            for (name, run) in [("the nearer", near), ("the further", further)] {
                let new = world.window.quote(&run.both(), 1, 1, now_ms());
                world.window.assert_here(&new, &run.both(), 1, &format!("{what}, {name} of the two runs"));
            }
        }
    }
}

/// A quote of a run that had no twin, a clear that erased the history, and ONE run of the same command that began near the moment of the quote (within the reach of two clocks) with nothing else of that command
/// in the picture: where the server names its runs and the window was told where the names had got to when it was sent its first picture, the run that is left is not taken for the quoted one, whichever way the clocks
/// are apart and whether or not the window heard the clear. The run that is there has a quote of its own, which is found.
#[test]
fn a_quote_of_a_run_that_a_clear_erased_is_gone_where_the_picture_has_one_run_of_its_command_that_began_near_it_and_the_server_names_its_runs() {
    let lines = ["Sun Dec 20", "10:00:01"];
    for skew in [-40, 0, 40, 120, 249] {
        for missed in [true, false] {
            let mut world = World::new(40, 30, 400, false, skew);
            world.server.taps = Taps::naming();
            world.pause = 100;
            // The window is sent the picture of the pane, and the name that the server has got to, before it hears a run.
            world.mend();
            let first = world.run("date", &lines, 0);
            let old = world.window.quote(&[first.window], 1, 1, now_ms());
            let what = format!("skew {skew}, the clear missed by the window: {missed}");
            assert!(old.record.run.as_ref().is_some_and(|run| !run.twin && run.serial.is_some_and(|name| name != excerpt::UNNAMED)), "{what}: no other run of the command was near it, and the run has the server's name");
            if missed {
                world.cut();
            }
            world.clear(CLEAR_ERASING_HISTORY);
            let near = world.run("date", &lines, 0);
            assert!(near.server.abs_diff(first.window) <= HEARD_APART_MS, "{what}: the one run that is left is within the reach of the quote's moment, and is no other than the one that a clear erased");
            if !missed {
                world.cut();
            }
            world.mend();
            assert_eq!(world.window.standing(&old), Standing::Gone, "{what}");
            let new = world.window.quote(&near.both(), 1, 1, now_ms());
            world.window.assert_here(&new, &near.both(), 1, &what);
        }
    }
}

/// A quote that was taken where the server named none of its runs, a server that is then replaced by a build that names them (the pane keeps its rows and their marks), a clear that erased the history and ONE run of the
/// same command that began near the moment of the quote: a window that is sent the picture does not show the quote at that run, which the server named and which began after the quote was taken. Whichever way the clocks
/// are apart, and whether or not the window heard the clear. The run that is there has a quote of its own, which is found.
#[test]
fn a_quote_of_a_run_that_no_name_was_given_is_gone_where_the_server_began_to_name_its_runs_before_a_clear_and_a_reconnect() {
    let lines = ["Sun Dec 20", "10:00:01"];
    for skew in [-40, 0, 40, 120, 249] {
        for missed in [true, false] {
            let mut world = World::new(40, 30, 400, false, skew);
            world.pause = 100;
            let first = world.run("date", &lines, 0);
            let old = world.window.quote(&[first.window], 1, 1, now_ms());
            let what = format!("skew {skew}, the clear missed by the window: {missed}");
            assert!(
                old.record.run.as_ref().is_some_and(|run| !run.twin && run.serial == Some(excerpt::UNNAMED)),
                "{what}: no other run of the command was near it, and no name was given to the run"
            );
            // The server is replaced by a build that names its runs, and it keeps the rows of the pane.
            world.server.taps = Taps::naming();
            if missed {
                world.cut();
            }
            world.clear(CLEAR_ERASING_HISTORY);
            let near = world.run("date", &lines, 0);
            assert!(near.server.abs_diff(first.window) <= HEARD_APART_MS, "{what}: the one run that is left is within the reach of the quote's moment, and is no other than the one that a clear erased");
            if !missed {
                world.cut();
            }
            world.mend();
            assert!(
                Blocks::of(&world.server.term).started_at(near.server).is_some_and(|block| block.serial.is_some()),
                "{what}, the control: the server named the run that is left"
            );
            assert_eq!(world.window.standing(&old), Standing::Gone, "{what}");
            let new = world.window.quote(&near.both(), 1, 1, now_ms());
            world.window.assert_here(&new, &near.both(), 1, &what);
        }
    }
}

/// A name finds no run, for it is a count that the window and the server keep apart: after a reconnect the same run is found as far as its moment and its command say, the reach of two clocks, among runs of its command that
/// began a second before it and after and while the window was cut off, and not further. A pin of an earlier fix said that it was found wherever the clocks put its moment (half a minute off); it is mended to this fact.
#[test]
fn a_quote_comes_back_after_a_reconnect_by_its_moment_as_far_as_the_reach_of_two_clocks_and_the_name_of_its_run_does_not_carry_it_further() {
    let lines = ["Sun Dec 20", "10:00:01"];
    for skew in [-30_000i64, -1_000, -251, -249, 0, 249, 251, 1_000, 30_000] {
        let mut world = World::new(40, 30, 400, false, skew);
        world.server.taps = Taps::naming();
        world.clock = 1_000_000;
        world.mend();
        world.run("date", &lines, 0);
        let first = world.run("date", &lines, 0);
        world.run("date", &lines, 0);
        let quote = world.window.quote(&[first.window], 1, 1, now_ms());
        assert!(quote.record.run.as_ref().is_some_and(|run| run.serial.is_some_and(|name| name != excerpt::UNNAMED)), "skew {skew}: the window counted a name for the run");
        world.cut();
        world.run("date", &lines, 0);
        world.mend();
        let what = format!("skew {skew}");
        if skew.unsigned_abs() >= HEARD_APART_MS {
            assert_eq!(world.window.standing(&quote), Standing::Gone, "{what}: further than two clocks may be apart, and the same name is no proof");
        } else {
            world.window.assert_here(&quote, &first.both(), 1, &what);
        }
    }
}

/// A window that counted a start that the server did not is out of step: each name that it gives is the name of the next run to the server. Its quote is lost and is not shown at the run that has the name that it
/// carries, a run of the same command that the server named so, whichever way the clocks are apart.
#[test]
fn a_window_that_is_out_of_step_with_the_server_loses_its_quote_after_a_reconnect_and_never_finds_it_at_the_run_that_has_its_name() {
    let lines = ["Sun Dec 20", "10:00:01"];
    for skew in [-40, 0, 40] {
        let mut world = World::new(40, 30, 400, false, skew);
        world.server.taps = Taps::naming();
        world.mend();
        // A start that only the window heard, before the first command.
        world.window.hear(None, OUTPUT_BEGINS.as_bytes());
        let first = world.run("date", &lines, 0);
        let second = world.run("date", &lines, 0);
        let quote = world.window.quote(&[first.window], 1, 1, now_ms());
        let other = Blocks::of(&world.server.term).started_at(second.server).and_then(|block| block.serial);
        let what = format!("skew {skew}");
        assert_eq!(quote.record.run.as_ref().and_then(|run| run.serial), other, "{what}, the control: the name that the window counted for the run is the name of the server's next run");
        world.cut();
        world.mend();
        assert_eq!(world.window.standing(&quote), Standing::Gone, "{what}: not at the run of its name, and not at the run that began where its moment is");
    }
}

/// The name that ends a picture is what the window goes on from after that picture and no other: a window that is sent a picture again goes on from the name that ends the new one (the server has counted starts that the
/// window did not hear), and a picture that has no name at its end (a server of an earlier build) leaves it naming nothing, so a name that is older than the rows is never used.
#[test]
fn a_window_goes_on_from_the_name_that_ends_the_last_picture_it_was_sent_and_from_none_older() {
    let lines = ["Sun Dec 20", "10:00:01"];
    let mut world = World::new(40, 30, 400, false, 40);
    world.server.taps = Taps::naming();
    world.mend();
    world.run("date", &lines, 0);
    // The window is cut off while the server hears two runs, and is sent the picture again.
    world.cut();
    world.run("date", &lines, 0);
    world.run("date", &lines, 0);
    world.mend();
    let third = world.run("date", &lines, 0);
    let window_named = {
        let term = world.window.term.lock();
        Blocks::of(&*term).started_at(third.window).and_then(|block| block.serial)
    };
    let server_named = Blocks::of(&world.server.term).started_at(third.server).and_then(|block| block.serial);
    assert!(server_named.is_some());
    assert_eq!(window_named, server_named, "the run that both heard after the second picture has the name that the server counted, which is not the one that follows the name of the first picture");
    // A picture of a server that names no run: the window names none of what it hears after it.
    world.server.taps = Taps::default();
    world.cut();
    world.mend();
    let fourth = world.run("date", &lines, 0);
    let unnamed = {
        let term = world.window.term.lock();
        Blocks::of(&*term).started_at(fourth.window).map(|block| block.serial)
    };
    assert_eq!(unnamed, Some(None), "the run is there and has no name");
}

/// A window that asked the server for the pane is sent no picture of it until its link breaks, and hears every run from the first: what the server says first of the pane is the name that its runs begin from (`Taps::seed`,
/// `Sink::feed`), so a quote of a run heard before the break has the name that the picture gives the run, and the press on it after the break finds the run (it was said to be no longer in the Terminal, with its rows there,
/// because the quote said that no name was given to its run and the picture's run had one). Two different commands that began within the reach of two clocks of each other, whichever way the clocks are apart, and
/// the line broken twice. And the same window, a clear that erased the quoted run and ONE run of its command that began near its moment: that run has another name, the quote is gone as ever, and the run that is
/// there has a quote of its own, which is found.
#[test]
fn a_quote_taken_in_a_pane_that_the_window_asked_for_is_found_after_the_first_reconnect_and_not_at_another_run_of_its_command() {
    let lines = ["Sun Dec 20", "10:00:01"];
    for skew in [-40, 0, 40, 120, 249] {
        let what = format!("skew {skew}");
        let mut world = World::new(40, 30, 400, false, skew);
        world.server.taps = Taps::naming();
        // The server says the name that its runs begin from before the shell says a word, and no picture is sent after it.
        world.window.hear(None, &world.server.taps.seed());
        world.pause = 100;
        let first = world.run("echo HARBOR216", &["HARBOR216"], 0);
        let second = world.run("echo HARBOR217", &["HARBOR217"], 0);
        let one = world.window.quote(&[first.window], 0, 0, now_ms());
        let two = world.window.quote(&[second.window], 0, 0, now_ms());
        for quote in [&one, &two] {
            assert!(
                quote.record.run.as_ref().is_some_and(|run| !run.twin && run.serial.is_some_and(|name| name != excerpt::UNNAMED)),
                "{what}: the window gave the run the name that the server gave it, with no picture"
            );
        }
        for round in ["the first reconnect", "the second"] {
            world.cut();
            world.mend();
            world.window.assert_here(&one, &first.both(), 0, &format!("{what}, {round}"));
            world.window.assert_here(&two, &second.both(), 0, &format!("{what}, {round}"));
        }
        for missed in [true, false] {
            let what = format!("{what}, the clear missed by the window: {missed}");
            let mut world = World::new(40, 30, 400, false, skew);
            world.server.taps = Taps::naming();
            world.window.hear(None, &world.server.taps.seed());
            world.pause = 100;
            let first = world.run("date", &lines, 0);
            let old = world.window.quote(&[first.window], 1, 1, now_ms());
            assert!(
                old.record.run.as_ref().is_some_and(|run| !run.twin && run.serial.is_some_and(|name| name != excerpt::UNNAMED)),
                "{what}: no other run of the command was near it, and the run has the server's name"
            );
            if missed {
                world.cut();
            }
            world.clear(CLEAR_ERASING_HISTORY);
            let near = world.run("date", &lines, 0);
            assert!(near.server.abs_diff(first.window) <= HEARD_APART_MS, "{what}: the one run that is left is within the reach of the quote's moment, and is no other than the one that a clear erased");
            if !missed {
                world.cut();
            }
            world.mend();
            assert_eq!(world.window.standing(&old), Standing::Gone, "{what}");
            let new = world.window.quote(&near.both(), 1, 1, now_ms());
            world.window.assert_here(&new, &near.both(), 1, &what);
        }
    }
}

/// The name that the server says first of a pane is taken as the first thing that the window hears and as nothing after it: a frame that has more in it than the name, a name that comes after a word of the program (a
/// program may print the command), and one that comes after a picture (which carries the name of its own, `Sink::restore`), name no run of the window.
#[test]
fn the_name_that_a_server_says_first_of_a_pane_is_taken_only_as_the_first_and_whole_frame_that_the_window_hears() {
    const NAME: &[u8] = b"\x1b]7772;42\x07";
    let lines = ["Sun Dec 20", "10:00:01"];
    // The name that the first run of the window has once the window has been told `frames`, one after another, before the shell says its first run: none given, as the quote says it.
    fn first_run_after(frames: &[&[u8]], lines: &[&str]) -> Option<u64> {
        let mut world = World::new(40, 30, 400, false, 0);
        for frame in frames {
            world.window.hear(None, frame);
        }
        let ran = world.run("date", lines, 0);
        world.window.quote(&[ran.window], 1, 1, now_ms()).record.run.and_then(|run| run.serial)
    }
    let none_given = Some(excerpt::UNNAMED);
    assert_eq!(first_run_after(&[], &lines), none_given, "the control: a window that was told no name names no run");
    assert!(first_run_after(&[NAME], &lines).is_some_and(|name| name != excerpt::UNNAMED), "the name came first, by itself: the window names its runs");
    assert!(first_run_after(&[NAME, NAME], &lines).is_some_and(|name| name != excerpt::UNNAMED), "a second one is no other name, and the first stands");
    assert_eq!(first_run_after(&[&b"hello\r\n"[..], NAME], &lines), none_given, "a word of the program came first: the name after it is the program's");
    assert_eq!(first_run_after(&[&b"hello\r\n\x1b]7772;42\x07"[..]], &lines), none_given, "a frame that says more than the name is no name that the server said by itself");
    assert_eq!(first_run_after(&[&b"\x1b]7772;42\x07hello\r\n"[..]], &lines), none_given, "nor is one that more bytes follow");
    let mut world = World::new(40, 30, 400, false, 0);
    world.mend();
    world.window.hear(None, NAME);
    let ran = world.run("date", &lines, 0);
    let after_a_picture = world.window.quote(&[ran.window], 1, 1, now_ms()).record.run.and_then(|run| run.serial);
    assert_eq!(after_a_picture, none_given, "a picture of a server that names none was put in: the name after it is the program's");
}

/// What a run keeps that had a twin, and what a run keeps that had none: the first is found by its own moment where the clocks agree, at the rows of its own run and not of its twin's; the second is found by the
/// moment of the server's clock, whichever way that clock is off, among runs of its command that began a second before it and after.
#[test]
fn a_quote_that_had_a_twin_returns_by_its_own_moment_and_one_that_had_none_returns_by_the_clock_of_the_server() {
    let lines = ["Sun Dec 20", "10:00:01"];
    let mut world = World::new(40, 30, 400, false, 0);
    world.pause = 100;
    let first = world.run("date", &lines, 0);
    let second = world.run("date", &lines, 0);
    let one = world.window.quote(&[first.window], 1, 1, now_ms());
    let two = world.window.quote(&[second.window], 1, 1, now_ms());
    world.cut();
    world.mend();
    world.window.assert_here(&one, &first.both(), 1, "the first of two runs, by a clock that agrees");
    world.window.assert_here(&two, &second.both(), 1, "the second of two runs, by a clock that agrees");
    assert_ne!(world.window.row_of(&first.both(), 1), world.window.row_of(&second.both(), 1), "they are on two places");
    for skew in [-249, -120, 120, 249] {
        let mut world = World::new(40, 30, 400, false, skew);
        let before = world.run("date", &lines, 0);
        let alone = world.run("date", &lines, 0);
        let after = world.run("date", &lines, 0);
        let quote = world.window.quote(&[alone.window], 1, 1, now_ms());
        let what = format!("skew {skew}");
        assert!(quote.record.run.as_ref().is_some_and(|run| !run.twin), "{what}: the runs before it and after it began a second off");
        world.cut();
        world.mend();
        world.window.assert_here(&quote, &alone.both(), 1, &what);
        let rows = [before, alone, after].map(|run| world.window.row_of(&run.both(), 1));
        assert!(rows[0] != rows[1] && rows[1] != rows[2], "{what}: the three runs are on three places: {rows:?}");
    }
}

#[test]
fn lines_that_the_history_let_go_of_are_gone_and_never_found_in_a_run_that_says_the_same() {
    let lines = ["a1", "a2", "a3", "a4"];
    let mut world = World::new(30, 6, 24, false, 0);
    let first = world.run("make", &lines, 0);
    world.run("make", &lines, 0);
    world.run("make", &lines, 0);
    let old = world.window.quote(&[first.window], 2, 2, now_ms());
    let mut last = first;
    for _ in 0..8 {
        last = world.run("make", &lines, 0);
    }
    let new = world.window.quote(&[last.window], 2, 2, now_ms());
    for connected in [true, false] {
        if !connected {
            world.cut();
            world.mend();
        }
        assert_eq!(world.window.standing(&old), Standing::Gone, "connected {connected}");
        world.window.assert_here(&new, &last.both(), 2, &format!("connected {connected}"));
    }
}

#[test]
fn a_command_that_is_marked_by_a_picture_taken_while_its_prompt_was_open_is_the_one_quoted_from() {
    for old in [false, true] {
        let mut world = World::new(40, 12, 400, old, 0);
        world.begin("ls");
        world.print(&["a.txt", "b.txt"]);
        world.end(0);
        // The window is sent the picture while the prompt is being drawn: it heard its beginning from no one, and a server of an earlier build does not say that it has begun.
        world.cut();
        world.open_prompt();
        world.mend();
        world.close_prompt();
        let make = world.run("make", &["built", "ok"], 0);
        let what = format!("server of an earlier build: {old}");
        assert_eq!(world.window.command_of(&make.both()).as_deref(), Some("make"), "{what}");
        let quote = world.window.quote(&make.both(), 0, 0, now_ms());
        let run = quote.record.run.clone().expect("a run");
        assert_eq!((run.digest, run.first), (crate::excerpt::digest("make"), 1), "{what}");
        world.window.assert_here(&quote, &make.both(), 0, &what);
        world.cut();
        world.mend();
        world.window.assert_here(&quote, &make.both(), 0, &format!("{what}, after another picture"));
    }
}

#[test]
fn a_run_that_was_half_done_at_the_cut_is_found_by_the_lines_quoted_before_it_and_after_it() {
    let mut world = World::new(40, 12, 400, false, 120);
    world.run("ls", &["a.txt"], 0);
    let long = world.begin("make");
    world.print(&["compiling", "linking"]);
    let early = world.window.quote(&[long.window], 0, 0, now_ms());
    world.cut();
    world.print(&["linked", "ok"]);
    world.mend();
    world.print(&["after"]);
    world.end(0);
    world.window.assert_here(&early, &long.both(), 0, "quoted before the cut");
    let at = world.window.sink.restored_at().expect("a picture came") + 1_000;
    let late = world.window.quote(&long.both(), 4, 4, at);
    world.window.assert_here(&late, &long.both(), 4, "quoted after the picture");
    world.cut();
    world.mend();
    world.window.assert_here(&early, &long.both(), 0, "quoted before the cut, after a second picture");
    world.window.assert_here(&late, &long.both(), 4, "quoted after the first picture, after a second");
}

#[test]
fn a_width_that_wraps_the_rows_again_takes_the_mark_off_the_first_cell_of_its_row_and_settle_puts_it_back() {
    // The prompt is longer than twelve cells and shorter than a hundred: at twelve its end is on the second row of it, at a hundred in the middle of the only one.
    for (from, to) in [(12, 100), (100, 12)] {
        let mut server = Server::new(from, 12, 400, false);
        server.hear(None, &format!("{PROMPT_BEGINS}{LONG}{PROMPT_ENDS}ls\r\n"));
        server.hear(Some(10_000), OUTPUT_BEGINS);
        server.hear(None, "a.txt\r\n");
        server.resize_as_before(to, 12);
        let typed = |server: &Server| Blocks::of(&server.term).started_at(10_000).map(|block| block.command_text(&server.term));
        assert_ne!(typed(&server).as_deref(), Some("ls"), "{from} to {to}: where the emulator leaves the mark it does not say where the command is");
        crate::marks::settle(&mut server.term);
        assert_eq!(typed(&server).as_deref(), Some("ls"), "{from} to {to}");
        let once = crate::marks::marks(&server.term);
        crate::marks::settle(&mut server.term);
        assert_eq!(crate::marks::marks(&server.term), once, "{from} to {to}: put back once, and left where it is after");
    }
}

#[test]
fn the_end_of_a_prompt_that_began_before_the_picture_is_marked_for_cursios_shell_and_for_no_other() {
    let heard = |mut taps: Taps, bytes: &str| taps.hear(bytes.as_bytes()).into_iter().map(|(_, tap)| tap).collect::<Vec<_>>();
    assert!(heard(Taps::default(), PROMPT_ENDS).is_empty(), "where the scanner was given no picture, an end with no beginning has no prompt that it could mark");
    assert_eq!(heard(Taps::after_picture(), PROMPT_ENDS), [osc::Tap::PromptEnd { up: 0 }]);
    assert!(heard(Taps::after_picture(), "\x1b]133;B\x07").is_empty(), "the end of a prompt of another shell may be the end of one that asks for the rest of a command");
    let mut taps = Taps::after_picture();
    assert_eq!(taps.hear(PROMPT_ENDS.as_bytes()).len(), 1);
    assert!(taps.hear(PROMPT_ENDS.as_bytes()).is_empty(), "only the first end: the next has no beginning either");
    let mut taps = Taps::after_picture();
    assert_eq!(taps.hear(format!("{PROMPT_BEGINS}{SHORT}{PROMPT_ENDS}").as_bytes()).len(), 1);
    assert!(taps.hear(PROMPT_ENDS.as_bytes()).is_empty(), "a beginning that was heard is the picture's answer: an end that has none is not marked");
}

#[test]
fn a_window_is_told_that_the_prompt_open_at_its_picture_asks_for_the_rest_of_a_command_and_does_not_mark_its_end() {
    let mut server = Server::new(40, 12, 400, false);
    server.hear(None, &format!("{PROMPT_BEGINS}{SHORT}{PROMPT_ENDS}echo \"one\r\n\x1b]133;A;k=s;cursio\x07> "));
    let told = server.taps.pending_for(&server.parser);
    assert_eq!(told, b"\x1b]133;A;k=s;cursio\x07".to_vec());
    let mut window = Taps::after_picture();
    assert!(window.hear(&told).is_empty());
    assert!(window.hear(PROMPT_ENDS.as_bytes()).is_empty(), "the end of a prompt that asks for the rest of a command is not marked");
}

/// The window that heard a clear and the command run again after it, or was cut off from the server before them and has the picture of what it missed: either way the same words said by two runs
/// are two quotes, and each is where the lines of its own run are, by the rows that the picture made.
#[test]
fn two_quotes_that_say_the_same_stay_with_their_own_runs_after_a_clear_that_kept_the_history_and_a_reconnect() {
    let lines = ["ok", "ok", "ok", "built", "ok", "ok"];
    for skew in [-200, 0, 120, 249] {
        for missed in [true, false] {
            let mut world = World::new(40, 30, 400, false, skew);
            let first = world.run("make", &lines, 0);
            let second = world.run("make", &lines, 0);
            let at = now_ms();
            // The third of the lines that say "ok" in a row, in each run, and the one that stands after the line between them.
            let one = world.window.quote(&[first.window], 2, 2, at);
            let two = world.window.quote(&[second.window], 2, 2, at);
            let after = world.window.quote(&[second.window], 4, 4, at);
            let what = format!("skew {skew}, the clear missed by the window: {missed}");
            assert_eq!(one.text, two.text, "{what}: the same words");
            assert_ne!(one.stem(), two.stem(), "{what}: said by two runs they are two quotes");
            if missed {
                world.cut();
            }
            world.clear(CLEAR_KEEPING_HISTORY);
            let third = world.run("make", &lines, 0);
            if !missed {
                world.cut();
            }
            world.mend();
            world.window.assert_here(&one, &first.both(), 2, &what);
            world.window.assert_here(&two, &second.both(), 2, &what);
            world.window.assert_here(&after, &second.both(), 4, &what);
            let rows = [first, second, third].map(|run| world.window.row_of(&run.both(), 2));
            assert!(rows[0] != rows[1] && rows[1] != rows[2] && rows[0] != rows[2], "{what}: the three runs say it on three places: {rows:?}");
        }
    }
}

/// A clear that erased the history is the lines of every older run gone, wherever the window was when it came: no quote of them is shown at the rows of a run that says the same, and the quote of that run is.
#[test]
fn quotes_of_lines_that_a_clear_erased_are_gone_after_a_reconnect_and_not_found_in_the_run_that_says_the_same() {
    let lines = ["ok", "ok", "built"];
    for skew in [-200, 0, 120, 249] {
        for missed in [true, false] {
            let mut world = World::new(40, 30, 400, false, skew);
            let first = world.run("make", &lines, 0);
            let second = world.run("make", &lines, 0);
            let at = now_ms();
            let one = world.window.quote(&[first.window], 1, 1, at);
            let two = world.window.quote(&[second.window], 1, 1, at);
            let what = format!("skew {skew}, the clear missed by the window: {missed}");
            if missed {
                world.cut();
            }
            world.clear(CLEAR_ERASING_HISTORY);
            let third = world.run("make", &lines, 0);
            if !missed {
                world.cut();
            }
            world.mend();
            assert_eq!(world.window.standing(&one), Standing::Gone, "{what}: the first run");
            assert_eq!(world.window.standing(&two), Standing::Gone, "{what}: the second run");
            assert_eq!(world.window.command_of(&first.both()), None, "{what}: the rows of the first run are gone");
            assert_eq!(world.window.command_of(&second.both()), None, "{what}: and those of the second");
            // The same command that says the same words, after the clear, is another run: its own quote is found at its own rows.
            let new = world.window.quote(&third.both(), 1, 1, now_ms());
            assert_ne!(new.stem(), one.stem(), "{what}: it is a quote of its own");
            world.window.assert_here(&new, &third.both(), 1, &what);
            // The words of a quote are what they were.
            assert_eq!((one.text.trim(), two.text.trim()), ("ok", "ok"), "{what}");
        }
    }
}

/// A prompt that says the folder that the shell is in (`OSC 7`) before it ends, as the shells that say so do.
fn in_folder(folder: &str) -> String {
    format!("\x1b]7;file://{folder}\x07{SHORT}")
}

/// A quote taken where nothing names the runs of the pane (a server of an earlier build), a clear that erased the history, and ONE run of the same command that began near the moment of the quote (within the reach of
/// two clocks) with nothing else of that command in the picture: the run that is left is not the quoted one where it was typed in another folder or ended another way, whichever way the clocks are apart and whether or not
/// the window heard the clear. The run that is there has a quote of its own, which is found.
#[test]
fn a_quote_of_a_run_that_a_clear_erased_is_gone_where_the_one_run_left_of_its_command_was_typed_in_another_folder_or_ended_another_way_and_no_run_is_named() {
    let lines = ["Sun Dec 20", "10:00:01"];
    for skew in [-40, 0, 40, 120, 249] {
        for missed in [true, false] {
            for (change, folder, exit) in [("the folder", "/work/b", 0), ("the status", "/work/a", 1), ("both", "/work/b", 1)] {
                let mut world = World::new(40, 30, 400, false, skew);
                world.pause = 100;
                world.prompt = in_folder("/work/a");
                let first = world.run("date", &lines, 0);
                let old = world.window.quote(&[first.window], 1, 1, now_ms());
                let what = format!("skew {skew}, the clear missed by the window: {missed}, {change} of the run that is left is another");
                let kept = old.record.run.clone().expect("the quote lies in a run");
                assert!(!kept.twin && kept.serial == Some(excerpt::UNNAMED), "{what}: no other run of the command was near it, and no name was given to it");
                assert_eq!((kept.cwd.as_deref(), kept.exit), (Some("/work/a"), Some(0)), "{what}: the quote knows where its run was typed and how it ended");
                if missed {
                    world.cut();
                }
                world.prompt = in_folder(folder);
                world.clear(CLEAR_ERASING_HISTORY);
                let near = world.run("date", &lines, exit);
                assert!(near.server.abs_diff(first.window) <= HEARD_APART_MS, "{what}: the one run that is left is within the reach of the quote's moment");
                if !missed {
                    world.cut();
                }
                world.mend();
                assert!(Blocks::of(&world.server.term).started_at(near.server).is_some_and(|block| block.serial.is_none()), "{what}, the control: the server named no run, so no name refuses it");
                assert_eq!(world.window.standing(&old), Standing::Gone, "{what}");
                let new = world.window.quote(&near.both(), 1, 1, now_ms());
                world.window.assert_here(&new, &near.both(), 1, &what);
            }
        }
    }
}

/// What a quote knows of its run only refuses and never finds: the same run, heard by the server a little apart either way (to the reach of two clocks), which the pane and the server both say was typed in a folder and ended
/// with a status, is still found at its own rows after a reconnect where the picture has no other run of its command, and so is one that nothing is said of.
#[test]
fn a_quote_comes_back_after_a_reconnect_where_the_folder_and_the_status_of_its_run_are_what_the_picture_says_too() {
    let lines = ["Sun Dec 20", "10:00:01"];
    for skew in [-249, -120, -1, 0, 1, 120, 249] {
        for (folder, exit) in [(Some("/work/a"), 0), (Some("/work/a"), 2), (None, 0), (None, 3)] {
            let mut world = World::new(40, 30, 400, false, skew);
            if let Some(folder) = folder {
                world.prompt = in_folder(folder);
            }
            let first = world.run("date", &lines, exit);
            let quote = world.window.quote(&[first.window], 1, 1, now_ms());
            let what = format!("skew {skew}, folder {folder:?}, status {exit}");
            let kept = quote.record.run.clone().expect("the quote lies in a run");
            assert_eq!((kept.cwd.as_deref(), kept.exit, kept.twin), (folder, Some(exit), false), "{what}");
            world.cut();
            world.run("ls", &["a.txt"], 0);
            world.mend();
            world.window.assert_here(&quote, &first.both(), 1, &what);
        }
    }
}

/// A record that says another folder than the one that the rows of the run were typed in refuses them, at the moment that the quote has and at one that another clock put near it; the same folder said another way,
/// which is how a window and a server of two kinds of computer may say it, is the same folder and refuses nothing.
#[test]
fn a_quote_is_refused_the_rows_of_a_run_that_was_typed_in_another_folder_and_not_those_where_the_folder_is_said_another_way() {
    let lines = ["Sun Dec 20", "10:00:01"];
    for skew in [-40, 0, 40] {
        let mut world = World::new(40, 30, 400, false, skew);
        world.prompt = in_folder("/work/a");
        let first = world.run("date", &lines, 0);
        let quote = world.window.quote(&[first.window], 1, 1, now_ms());
        world.cut();
        world.mend();
        world.window.assert_here(&quote, &first.both(), 1, &format!("skew {skew}"));
        // The folder says the same in the other spellings that a window and a server of two kinds of computer give it.
        for same in ["/work/a/", "/work/a//"] {
            let mut again = quote.clone();
            again.record.run.as_mut().expect("the quote lies in a run").cwd = Some(same.to_string());
            world.window.assert_here(&again, &first.both(), 1, &format!("skew {skew}, the folder is said {same:?}"));
        }
        let mut elsewhere = quote.clone();
        elsewhere.record.run.as_mut().expect("the quote lies in a run").cwd = Some("/work/b".to_string());
        assert_eq!(world.window.standing(&elsewhere), Standing::Gone, "skew {skew}: the same moment and the same command, in another folder, is another run");
    }
}

/// A folder is said by a computer in its own way: the window and the server of two kinds of computer read the same words of a shell into a drive in different ways, and with the last separator or without it.
#[test]
fn two_ways_of_saying_a_folder_are_one_folder_where_two_kinds_of_computer_read_the_same_words_of_a_shell() {
    for (mine, theirs) in [
        ("/work/app", "/work/app"),
        ("/work/app", "/work/app/"),
        ("/mnt/c/Users/me/app", "C:\\Users\\me\\app"),
        ("/c/Users/me/app", "C:\\Users\\me\\app"),
        ("/C:/Users/me/app", "C:\\Users\\me\\app"),
        ("C:\\Users\\me\\app", "c:\\users\\me\\app\\"),
    ] {
        assert!(same_folder(mine, theirs), "{mine:?} and {theirs:?}");
        assert!(same_folder(theirs, mine), "{theirs:?} and {mine:?}");
    }
    // A quote from a Unix shell must not land on the output of another folder that differs only in case.
    assert!(!same_folder("/work/a", "/WORK/A"));
    assert!(!same_folder(r"/work/a\b", "/work/a/b"));
    for (mine, theirs) in [("/work/app", "/work/other"), ("/work/app", "/work/app/src"), ("/mnt/c/Users/me", "/mnt/d/Users/me"), ("C:\\Users\\me", "D:\\Users\\me"), ("/home/me", "/")] {
        assert!(!same_folder(mine, theirs), "{mine:?} and {theirs:?}");
        assert!(!same_folder(theirs, mine), "{theirs:?} and {mine:?}");
    }
}

/// What all the lines of a run come to (`Run::output`) as the window and the server each read it: the same number at every width of the pane, none for a run that is still going and for one that printed nothing, another
/// for other lines, and the same where only the blanks that end a line and the empty lines that end the output are other.
#[test]
fn what_the_lines_of_a_run_come_to_is_the_same_in_the_window_and_the_server_at_any_width_and_is_none_for_a_run_that_has_not_ended() {
    let mut world = World::new(40, 30, 400, false, 0);
    let both = |world: &World, stamps: Stamps| -> (Option<u64>, Option<u64>) {
        let term = world.window.term.lock();
        let window = Blocks::of(&*term).started_at(stamps.window).and_then(|block| output_of(&*term, block));
        let server = Blocks::of(&world.server.term).started_at(stamps.server).and_then(|block| output_of(&world.server.term, block));
        (window, server)
    };
    let going = world.begin("make");
    world.print(&LINES);
    assert_eq!(both(&world, going), (None, None), "a run that is going prints more than the rows have");
    world.end(0);
    world.prompt();
    let (window, server) = both(&world, going);
    assert!(window.is_some() && window == server, "the window and the server read the same lines: {window:?} {server:?}");
    for width in [20, 100, 40] {
        world.resize(width, 30);
        assert_eq!(both(&world, going), (window, server), "the lines are the same where the pane is {width} wide");
    }
    let silent = world.run("true", &[], 0);
    assert_eq!(both(&world, silent), (None, None), "a run that printed nothing has no lines");
    let blanks: Vec<String> = LINES.iter().map(|line| format!("{line}  ")).chain(["".to_string(), "".to_string()]).collect();
    let blanks: Vec<&str> = blanks.iter().map(String::as_str).collect();
    let padded = world.run("make", &blanks, 0);
    assert_eq!(both(&world, padded), (window, server), "the blanks that end a line and the empty lines that end the output are no lines");
    let other = world.run("make", &["compiling a crate with a name that is longer than twenty cells", "ok", "done"], 0);
    let (other_window, other_server) = both(&world, other);
    assert!(other_window.is_some() && other_window == other_server && other_window != window, "other lines come to another number");
}

/// The lines that a quote's run printed only refuse and never find: the same run, which the server heard a little apart either way (as far as the reach of two clocks) and whose lines are wider than the pane, is found at
/// its own rows after a reconnect, whatever width the window and the server have been given, with the lines of the quote's run known.
#[test]
fn a_quote_comes_back_after_a_reconnect_where_the_lines_that_its_run_printed_are_those_of_the_picture_at_any_width_of_the_pane_and_the_server() {
    for skew in [-249, -1, 1, 249] {
        for (window, server) in [(40, 100), (100, 40), (40, 20), (20, 40), (30, 30)] {
            let mut world = World::new(window, 12, 400, false, skew);
            world.run("make", &LINES, 0);
            let second = world.run("make", &LINES, 0);
            world.run("make", &LINES, 0);
            let two = world.window.quote(&[second.window], 1, 2, now_ms());
            let what = format!("skew {skew}, pane {window}, server {server}");
            assert!(two.record.run.as_ref().is_some_and(|run| run.output.is_some() && !run.twin), "{what}: the quote knows the lines that its run printed, and no other run of the command was near it");
            world.cut();
            world.server.resize(server, 12);
            world.mend();
            world.window.resize(window, 12);
            world.window.assert_here(&two, &second.both(), 1, &what);
            // A quote that says nothing of the lines (a record that an earlier build kept) is found as it was.
            let mut said = two.clone();
            said.record.run.as_mut().expect("the quote lies in a run").output = None;
            world.window.assert_here(&said, &second.both(), 1, &format!("{what}, a quote that says nothing of the lines"));
        }
    }
}

/// A quote taken where nothing names the runs of the pane (a server of an earlier build), a clear that erased the history, and ONE run of the same command that began near the moment of the quote (within the reach of two
/// clocks), typed in the same folder and ended the same way, that says the quoted words and printed other lines besides: it is not the quoted run, whichever way the clocks are apart and whether or not the window heard the
/// clear. A record that says nothing of the lines (one that an earlier build kept) is found at it by its moment, as it was; the run that is there has a quote of its own, which is found.
#[test]
fn a_quote_of_a_run_that_a_clear_erased_is_gone_where_the_one_run_left_of_its_command_printed_other_lines_and_no_run_is_named() {
    // The command and clear each advance the clock by 100 ms. With 200 ms of skew the two runs have matching timestamps.
    for skew in [-40, 0, 40, 120, 200, 249] {
        for missed in [true, false] {
            let mut world = World::new(40, 30, 400, false, skew);
            world.pause = 100;
            world.prompt = in_folder("/work/a");
            let first = world.run("make", &["Compiling app", "warning: unused", "Finished in 2.1s"], 0);
            let old = world.window.quote(&[first.window], 0, 0, now_ms());
            let what = format!("skew {skew}, the clear missed by the window: {missed}");
            let kept = old.record.run.clone().expect("the quote lies in a run");
            assert!(!kept.twin && kept.serial == Some(excerpt::UNNAMED) && kept.output.is_some(), "{what}: no other run of the command was near it, no name was given to it, and its lines are known");
            if missed {
                world.cut();
            }
            world.clear(CLEAR_ERASING_HISTORY);
            let near = world.run("make", &["Compiling app", "error: mismatched types", "Finished in 3.4s"], 0);
            if skew == 200 {
                assert_eq!(near.server, first.window, "{what}");
            }
            assert!(near.server.abs_diff(first.window) <= HEARD_APART_MS, "{what}: the one run that is left is within the reach of the quote's moment");
            if !missed {
                world.cut();
            }
            world.mend();
            assert!(Blocks::of(&world.server.term).started_at(near.server).is_some_and(|block| block.serial.is_none()), "{what}, the control: the server named no run, so no name refuses it");
            assert_eq!(world.window.standing(&old), Standing::Gone, "{what}");
            let mut earlier = old.clone();
            earlier.record.run.as_mut().expect("the quote lies in a run").output = None;
            assert!(matches!(world.window.standing(&earlier), Standing::Here { .. }), "{what}, the control: a record that says nothing of the lines is found by its moment, as it was");
            let new = world.window.quote(&near.both(), 0, 0, now_ms());
            world.window.assert_here(&new, &near.both(), 0, &what);
        }
    }
}

#[test]
fn an_unnamed_run_at_the_exact_time_keeps_its_quote_when_more_output_arrives_during_a_cut() {
    let mut world = World::new(40, 30, 400, false, 0);
    let run = world.begin("make");
    world.print(&["Compiling app"]);
    let early = world.window.quote(&[run.window], 0, 0, now_ms());
    let kept = early.record.run.as_ref().unwrap();
    assert_eq!((kept.serial, kept.output), (Some(excerpt::UNNAMED), None));
    world.cut();
    world.print(&["Finished"]);
    world.end(0);
    world.mend();
    world.window.assert_here(&early, &run.both(), 0, "a command that was still printing at the cut");
}

/// The same where no clear erased the quoted run but the history let go of its rows (a pane that keeps few of them), before the command ran again within the reach of two clocks of the quote's moment: the run that is
/// left says the quoted words, and is not shown for the quoted run where it printed other lines, whether or not the window heard what filled the history.
#[test]
fn a_quote_of_a_run_that_the_history_let_go_of_is_gone_where_the_one_run_left_of_its_command_printed_other_lines_and_no_run_is_named() {
    let filler = ["filler"; 30];
    for skew in [-40, 0, 40, 120, 249] {
        for missed in [true, false] {
            let mut world = World::new(30, 6, 8, false, skew);
            world.pause = 100;
            let first = world.run("make", &["Compiling app", "warning: unused", "Finished in 2.1s"], 0);
            let old = world.window.quote(&[first.window], 0, 0, now_ms());
            let what = format!("skew {skew}, what filled the history missed by the window: {missed}");
            if missed {
                world.cut();
            }
            world.run("ls", &filler, 0);
            let near = world.run("make", &["Compiling app", "error: mismatched types", "Finished in 3.4s"], 0);
            assert!(near.server.abs_diff(first.window) <= HEARD_APART_MS, "{what}: the one run that is left is within the reach of the quote's moment");
            if !missed {
                world.cut();
            }
            world.mend();
            assert!(Blocks::of(&world.server.term).started_at(first.server).is_none(), "{what}, the control: the history of the server let go of the quoted run");
            assert_eq!(world.window.standing(&old), Standing::Gone, "{what}");
            let mut earlier = old.clone();
            earlier.record.run.as_mut().expect("the quote lies in a run").output = None;
            assert!(matches!(world.window.standing(&earlier), Standing::Here { .. }), "{what}, the control: a record that says nothing of the lines is found by its moment, as it was");
            let new = world.window.quote(&near.both(), 0, 0, now_ms());
            world.window.assert_here(&new, &near.both(), 0, &what);
        }
    }
}
