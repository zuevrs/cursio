//! A quote of lines that a pane heard a command print, looked for in the picture that the server sends of that pane. The pane and the server each stamp the moment that the command began by their own clock
//! (`osc::Taps`), so the same run has two moments a little apart, and a quote that was taken before the picture carries the pane's. The lines are found by the moment that the rows have (`standing_by`) and
//! never in another run: not in the run of a pane that took the number, not in another command, not where two runs are as near. The screens are made by a shell that says where its commands are, as in `tests`,
//! each with a clock of its own; the picture is the server's (`snapshot::snapshot`) put into a terminal that has heard nothing, as a window puts it in. No pane, no window and no server runs.

use super::*;
use crate::osc::{self, Taps};
use crate::testkit::term::Size;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::Osc52;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

struct Quiet;
impl EventListener for Quiet {}

/// A screen with a shell that says where its commands begin and end, and the clock that this screen hears it by.
struct Screen {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
    clock: u64,
    /// A prompt is drawn and waits for a command: the one that follows a command is not drawn twice.
    prompted: bool,
}

impl Screen {
    fn new(columns: usize, rows: usize, clock: u64) -> Screen {
        let term = Term::new(osc::emulator(100, Osc52::OnlyCopy), &Size(columns, rows), Quiet);
        Screen { term, parser: Processor::new(), taps: Taps::default(), clock, prompted: false }
    }

    /// The screen of a window that was put the picture `bytes` in: it has not heard the shell say a word, its clock says `clock` where its next command begins, and the prompt that the picture was made at
    /// is the one that waits.
    fn restored(columns: usize, rows: usize, clock: u64, bytes: &[u8]) -> Screen {
        let mut screen = Screen::new(columns, rows, clock);
        screen.parser.advance(&mut screen.term, bytes);
        screen.prompted = true;
        screen
    }

    fn feed(&mut self, text: &str) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, text.as_bytes());
    }

    fn prompt(&mut self) {
        if !self.prompted {
            self.feed("\x1b]133;A\x07~/p\r\n$ \x1b]133;B\x07");
            self.prompted = true;
        }
    }

    /// The command typed after the prompt, and the shell saying that its output begins: the moment that this screen's clock says.
    fn begin(&mut self, command: &str) -> u64 {
        self.prompt();
        self.feed(&format!("{command}\r\n"));
        let started = self.clock;
        self.taps.now = Some(started);
        self.feed("\x1b]133;C\x07");
        self.prompted = false;
        started
    }

    /// A whole run: the command, what it printed, its end and the prompt that follows. Where its output began, by this screen's clock; the next run begins a second later.
    fn run(&mut self, command: &str, output: &[&str], exit: i32) -> u64 {
        let started = self.begin(command);
        for line in output {
            self.feed(&format!("{line}\r\n"));
        }
        self.taps.now = Some(self.clock + 50);
        self.feed(&format!("\x1b]133;D;{exit}\x07"));
        self.clock += 1_000;
        self.prompt();
        started
    }

    fn blocks(&self) -> Blocks {
        Blocks::of(&self.term)
    }

    /// Line `nth` of what the run that began at `started` printed, selected whole and quoted.
    fn quote(&mut self, started: u64, nth: i32) -> Capture {
        let (first, _) = self.blocks().started_at(started).and_then(|block| block.output_range).expect("the run printed something that the rows still hold");
        let last = self.term.last_column();
        let mut selection = Selection::new(SelectionType::Lines, Point::new(Line(first.0 + nth), Column(0)), Side::Left);
        selection.update(Point::new(Line(first.0 + nth), last), Side::Right);
        self.term.selection = Some(selection);
        capture_in(&self.term, &self.blocks(), 5, Some("/work/app".to_string()), 42).expect("a quote")
    }
}

/// What the server sends of its screen: the screen as it holds it, with the marks of its commands in the rows.
fn picture_of(server: &mut Screen) -> Vec<u8> {
    crate::snapshot::snapshot(&mut server.term, None)
}

/// Where the quote stands in the picture of `server`, when it may be `apart` from the moment that the picture has.
fn standing_in_picture(server: &mut Screen, capture: &Capture, apart: u64) -> Standing {
    let window = Screen::restored(server.term.columns(), server.term.screen_lines(), 9_000, &picture_of(server));
    standing_by(&window.term, &window.blocks(), &capture.record, &capture.text, apart)
}

/// The rows of the screen that a quote stands in, as words.
fn words_of(screen: &Screen, standing: &Standing) -> String {
    let Standing::Here { top, bottom } = standing else { panic!("the quote does not stand in the rows: {standing:?}") };
    screen.term.bounds_to_string(Point::new(Line(*top), Column(0)), Point::new(Line(*bottom), screen.term.last_column())).trim_end().to_string()
}

#[test]
fn a_quote_is_found_in_the_picture_of_a_server_that_stamped_its_run_by_another_clock() {
    for skew in [-249i64, -40, -1, 1, 2, 40, 249] {
        let heard_at = 1_000u64.checked_add_signed(skew).expect("a time");
        let mut pane = Screen::new(40, 24, heard_at);
        let mut server = Screen::new(40, 24, 1_000);
        let heard = pane.run("make", &["built", "ok"], 0);
        assert_eq!((heard, server.run("make", &["built", "ok"], 0)), (heard_at, 1_000), "the pane and the server heard the run at two moments");
        let capture = pane.quote(heard, 0);
        assert_eq!(capture.text, "built");
        let window = Screen::restored(40, 24, 9_000, &picture_of(&mut server));
        assert!(window.blocks().started_at(heard).is_none(), "skew {skew}: the picture has not the moment that the quote has, and an exact look for it finds no run");
        assert_eq!(standing_in(&window.term, &window.blocks(), &capture.record, &capture.text), Standing::Gone, "skew {skew}: a pane that no picture came to is as exact as it was");
        let standing = standing_in_picture(&mut server, &capture, HEARD_APART_MS);
        assert_eq!(words_of(&window, &standing), "built", "skew {skew}: the quoted line, and no other");
    }
}

#[test]
fn a_quote_is_not_found_by_a_moment_that_is_further_off_than_two_clocks_may_be() {
    let mut pane = Screen::new(40, 24, 1_000);
    let heard = pane.run("make", &["built", "ok"], 0);
    let capture = pane.quote(heard, 0);
    // The same command with the same words, begun a little further off than the clocks of two hearers of one run may be, before and after: the pane that took the number, and not this one.
    for at in [1_000 - HEARD_APART_MS - 1, 1_000 + HEARD_APART_MS + 1, 2_000, 7_000] {
        let mut server = Screen::new(40, 24, at);
        server.run("make", &["built", "ok"], 0);
        assert_eq!(standing_in_picture(&mut server, &capture, HEARD_APART_MS), Standing::Gone, "begun at {at}");
    }
    // And at the farthest that they may be, it is the run.
    for at in [1_000 - HEARD_APART_MS, 1_000 + HEARD_APART_MS] {
        let mut server = Screen::new(40, 24, at);
        server.run("make", &["built", "ok"], 0);
        assert!(matches!(standing_in_picture(&mut server, &capture, HEARD_APART_MS), Standing::Here { .. }), "begun at {at}");
    }
}

#[test]
fn a_run_that_is_near_in_time_is_taken_for_the_quoted_one_only_if_it_is_the_same_command_and_the_only_one() {
    let mut pane = Screen::new(40, 24, 1_000);
    let heard = pane.run("make", &["built", "ok"], 0);
    let capture = pane.quote(heard, 0);
    // The same moment and the same words: the control, which the server of that pane says.
    let mut same = Screen::new(40, 24, 1_010);
    same.run("make", &["built", "ok"], 0);
    assert!(matches!(standing_in_picture(&mut same, &capture, HEARD_APART_MS), Standing::Here { .. }));
    // Another command that printed the same words.
    let mut other = Screen::new(40, 24, 1_010);
    other.run("cargo build", &["built", "ok"], 0);
    assert_eq!(standing_in_picture(&mut other, &capture, HEARD_APART_MS), Standing::Gone, "the words of the command are the quote's, or it is not the run");
    // The same command that printed other lines: the run is there, and the lines are not what they were.
    let mut changed = Screen::new(40, 24, 1_010);
    changed.run("make", &["linked", "ok"], 0);
    assert_eq!(standing_in_picture(&mut changed, &capture, HEARD_APART_MS), Standing::Changed);
    // Two runs of the same command that are both near: nothing says which one the quote is of, and neither is shown.
    let mut twice = Screen::new(40, 24, 1_010);
    twice.run("make", &["built", "ok"], 0);
    twice.clock = 1_120;
    twice.run("make", &["built", "ok"], 0);
    assert_eq!(standing_in_picture(&mut twice, &capture, HEARD_APART_MS), Standing::Gone);
    // And where the quote may not be apart from the moment at all, the same two runs are what they were: found by the moment that is the quote's own, exactly.
    let mut exact = Screen::new(40, 24, 1_000);
    exact.run("make", &["built", "ok"], 0);
    exact.clock = 1_120;
    exact.run("make", &["built", "ok"], 0);
    assert!(matches!(standing_in_picture(&mut exact, &capture, 0), Standing::Here { .. }));
}

#[test]
fn a_run_is_quoted_as_having_a_twin_where_the_same_command_began_within_twice_what_two_clocks_may_be_apart() {
    let mut pane = Screen::new(40, 60, 1_000);
    let first = pane.run("make", &["built", "ok"], 0);
    pane.clock = first + 2 * HEARD_APART_MS;
    let second = pane.run("make", &["built", "ok"], 0);
    // A second after that one, and the same words said by another command a little after it: neither has a twin.
    let third = pane.run("make", &["built", "ok"], 0);
    pane.clock = third + 100;
    let other = pane.run("cargo build", &["built", "ok"], 0);
    let twin_of = |pane: &mut Screen, started: u64| pane.quote(started, 0).record.run.expect("the quote lies in a run").twin;
    assert!(twin_of(&mut pane, first), "the same command began 500 ms after it");
    assert!(twin_of(&mut pane, second), "and it is the twin of that one");
    assert!(!twin_of(&mut pane, third), "a second after the one before it, and the one after it is another command");
    assert!(!twin_of(&mut pane, other), "the only run of its command");
}

#[test]
fn a_quote_of_a_run_that_had_a_twin_is_found_by_its_own_moment_and_by_no_other_though_one_run_is_near_it() {
    let mut pane = Screen::new(40, 60, 1_000);
    let first = pane.run("make", &["built", "ok"], 0);
    pane.clock = first + 100;
    pane.run("make", &["built", "ok"], 0);
    let twinned = pane.quote(first, 0);
    let mut lone = Screen::new(40, 60, 1_000);
    let only = lone.run("make", &["built", "ok"], 0);
    let single = lone.quote(only, 0);
    assert_eq!((twinned.record.run.as_ref().map(|run| run.twin), single.record.run.as_ref().map(|run| run.twin)), (Some(true), Some(false)));
    // The server has one run of the command, by a clock that is a little off: it is the run for a quote that had no twin, and for the one that had, nothing says that it is.
    for at in [1_000 - HEARD_APART_MS, 1_010, 1_000 + HEARD_APART_MS] {
        let mut server = Screen::new(40, 60, at);
        server.run("make", &["built", "ok"], 0);
        assert!(matches!(standing_in_picture(&mut server, &single, HEARD_APART_MS), Standing::Here { .. }), "begun at {at}: the quote that had no twin");
        assert_eq!(standing_in_picture(&mut server, &twinned, HEARD_APART_MS), Standing::Gone, "begun at {at}: the quote that had one");
    }
    // By its own moment it is found, at the rows of its own run and not of the twin's: this server heard both runs at the moments that the pane did.
    let mut server = Screen::new(40, 60, 1_000);
    server.run("make", &["built", "ok"], 0);
    server.clock = 1_100;
    server.run("make", &["built", "ok"], 0);
    let window = Screen::restored(40, 60, 9_000, &picture_of(&mut server));
    let standing = standing_by(&window.term, &window.blocks(), &twinned.record, &twinned.text, HEARD_APART_MS);
    let Standing::Here { top, .. } = standing else { panic!("the quote is not found by its own moment: {standing:?}") };
    let (rows, _) = window.blocks().started_at(1_000).and_then(|block| block.output_range).expect("the first run is in the picture");
    assert_eq!(top, rows.0, "the rows of the first run, and not of the second");
}

#[test]
fn a_run_that_has_a_twin_in_the_picture_is_not_taken_for_a_quote_by_the_nearness_of_its_moment_though_the_twin_is_further_off() {
    let mut pane = Screen::new(40, 60, 1_000);
    let heard = pane.run("make", &["built", "ok"], 0);
    let capture = pane.quote(heard, 0);
    assert_eq!(capture.record.run.as_ref().map(|run| run.twin), Some(false), "no other run of the command was near it when it was quoted");
    // The server has two runs of the command a little apart: the first is within the reach of the quote's moment, the second is not, and the first is the only one that is near.
    let mut two = Screen::new(40, 60, 1_000 + HEARD_APART_MS - 10);
    two.run("make", &["built", "ok"], 0);
    two.clock = 1_000 + HEARD_APART_MS + 90;
    two.run("make", &["built", "ok"], 0);
    assert_eq!(standing_in_picture(&mut two, &capture, HEARD_APART_MS), Standing::Gone);
    // The same first run, with no other beside it, is the run.
    let mut one = Screen::new(40, 60, 1_000 + HEARD_APART_MS - 10);
    one.run("make", &["built", "ok"], 0);
    assert!(matches!(standing_in_picture(&mut one, &capture, HEARD_APART_MS), Standing::Here { .. }));
}

#[test]
fn a_quote_may_be_apart_from_the_moment_only_once_a_picture_came_after_it_was_taken() {
    assert_eq!(apart_for(100, None), 0, "no picture has come: the moment that the rows have is the one that was heard here");
    assert_eq!(apart_for(100, Some(99)), 0, "the picture came before the quote, which was taken of the rows that it made");
    assert_eq!(apart_for(100, Some(100)), HEARD_APART_MS);
    assert_eq!(apart_for(100, Some(5_000)), HEARD_APART_MS);
}

#[test]
fn a_quote_stands_through_a_narrower_pane_and_a_pane_that_heard_nothing_of_what_went_before() {
    let long = "compiled all the crates in this tree";
    let mut pane = Screen::new(40, 24, 1_003);
    let mut server = Screen::new(40, 24, 1_000);
    let first = pane.run("make", &[long, "ok"], 0);
    server.run("make", &[long, "ok"], 0);
    let quoted = pane.quote(first, 1);
    assert_eq!(quoted.text, "ok");
    assert!(matches!(standing_in_picture(&mut server, &quoted, HEARD_APART_MS), Standing::Here { .. }), "the picture of the server");
    // The window is made narrower, and the server's lines wrap: the picture has the same lines on other rows.
    server.term.resize(Size(20, 24));
    let narrow = Screen::restored(20, 24, 9_000, &picture_of(&mut server));
    let standing = standing_by(&narrow.term, &narrow.blocks(), &quoted.record, &quoted.text, HEARD_APART_MS);
    assert_eq!(words_of(&narrow, &standing), "ok", "the line that was the second is found by its number, and not by the row that it was on");
    // The line broke and was mended: the window has a new scanner and hears what the program says next by a clock of its own, and quotes it.
    let mut window = Screen::restored(20, 24, server.clock + 7, &picture_of(&mut server));
    let heard = window.run("ls", &["Cargo.toml"], 0);
    let said = server.run("ls", &["Cargo.toml"], 0);
    assert_eq!(heard, said + 7, "the window heard the run seven milliseconds after the server");
    let listed = window.quote(heard, 0);
    assert_eq!(listed.text, "Cargo.toml");
    // The window is put the picture again, and finds both quotes: the one that the pane heard first, and the one that its mended line heard.
    for (what, capture, words) in [("the first run", &quoted, "ok"), ("the run after the line was mended", &listed, "Cargo.toml")] {
        let standing = standing_in_picture(&mut server, capture, HEARD_APART_MS);
        assert_eq!(words_of(&window, &standing), words, "{what}");
    }
    // Neither is taken for the other, though the pictures of the server hold both.
    assert_eq!(standing_in_picture(&mut server, &listed, 0), Standing::Gone, "an exact look finds nothing at the window's own moment");
}
